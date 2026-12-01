# Copyright: Anki Software, LLC and contributors
# License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

from __future__ import annotations

import re
from collections.abc import Callable
from concurrent.futures import Future
from dataclasses import dataclass
from functools import partial
from html import escape
from html.parser import HTMLParser
from typing import TYPE_CHECKING

from requests.exceptions import RequestException

from anki.httpclient import HttpClient
from anki.utils import int_time
from aqt.donation_sharing import DISCLOSURE_VERSION, SharingDialog, describe_sharing
from aqt.qt import (
    QCheckBox,
    QDialog,
    QDialogButtonBox,
    QFrame,
    QLabel,
    QLocale,
    QPushButton,
    Qt,
    QVBoxLayout,
    qconnect,
)
from aqt.utils import openLink, show_info, tooltip, tr

if TYPE_CHECKING:
    from aqt.main import AnkiQt

CAMPAIGN_PAGE = "https://jschoreels.github.io/anki-rwkv/donations.html"
PUBLICATION_FAQ = (
    "https://github.com/JSchoreels/anki/blob/"
    "9678893b4b379bf96cb2883f97db551e7c179962/FAQ.md"
    "#will-the-donated-review-dataset-be-made-public"
)
STATUS_URL = "https://jschoreels.github.io/anki-rwkv/data/donations.json"
UPLOAD_BROKER = (
    "https://anki-rwkv-donations.jonathan-schoreels.workers.dev/v1/upload-link"
)
AUTO_UPLOAD = "donationCampaignAutomaticUpload"
COLLECTION_ID = "donationCampaignCollectionId"
RELAY_CONSENT = "donationCampaignLargeUploadConsent"
REMINDER = "donationCampaignReminder"
CONSENT = "donationCampaignConsent"
DROPBOX_REQUEST = re.compile(r"https://www\.dropbox\.com/request/[A-Za-z0-9]+/?")


class DropboxRequestParser(HTMLParser):
    url: str | None = None

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        if tag != "a":
            return
        url = dict(attrs).get("href")
        if url and DROPBOX_REQUEST.fullmatch(url):
            self.url = url.rstrip("/")


@dataclass(frozen=True)
class Campaign:
    request_url: str
    totals: tuple[int, int] | None

    @property
    def consent(self) -> dict[str, str]:
        return {
            "disclosure": DISCLOSURE_VERSION,
            "broker": UPLOAD_BROKER,
            "request": self.request_url,
        }


def enrolled(profile: dict) -> bool:
    record = profile.get(CONSENT)
    if profile.get(AUTO_UPLOAD) is not True or not isinstance(record, dict):
        return False
    url = record.get("request")
    return (
        isinstance(url, str)
        and DROPBOX_REQUEST.fullmatch(url) is not None
        and record == Campaign(url, None).consent
    )


def stop_monthly(profile: dict) -> None:
    from aqt.donation_transfer import cancel_for_profile

    cancel_for_profile(profile)
    for key in (AUTO_UPLOAD, CONSENT, RELAY_CONSENT):
        profile.pop(key, None)


def _load_campaign(allowed: Callable[[], bool]) -> Campaign | None:
    if not allowed():
        return None
    with HttpClient() as client:
        client.timeout = 5
        # A redirect would contact a location outside the disclosed lookup.
        client.session.max_redirects = 0
        parser = DropboxRequestParser()
        try:
            with client.get(CAMPAIGN_PAGE) as page:
                page.raise_for_status()
                parser.feed(page.text)
        except RequestException:
            return None
        if not parser.url:
            return None
        totals = None
        if not allowed():
            return None
        try:
            with client.get(STATUS_URL) as status:
                status.raise_for_status()
                data = status.json()["donations"]
                donors, reviews = data["donors_with_reviews"], data["reviews_unique"]
                if type(donors) is int and type(reviews) is int:
                    totals = (donors, reviews)
        except (RequestException, ValueError, KeyError, TypeError):
            pass  # The file request still works when the optional totals are unavailable.
        return Campaign(parser.url, totals)


def setup_support_menu(mw: AnkiQt) -> None:
    menu = mw.form
    sharing = menu.menuSupport.addAction(tr.qt_misc_campaign_preferences())
    menu.menuSupport.insertAction(menu.actionCampaignDetails, sharing)
    qconnect(sharing.triggered, lambda: SharingDialog(mw, mw).exec())

    def update() -> None:
        profile = mw.pm.profile
        available = profile is not None and bool(mw.col)
        menu.actionCampaignUpload.setEnabled(available)
        sharing.setEnabled(available)
        menu.actionStopMonthlyUploads.setEnabled(
            profile is not None and enrolled(profile)
        )

    def stop() -> None:
        if (profile := mw.pm.profile) is not None:
            stop_monthly(profile)
            mw.pm.save()

    qconnect(menu.menuSupport.aboutToShow, update)
    qconnect(
        menu.actionCampaignUpload.triggered, lambda: check_campaign(mw, manual=True)
    )
    qconnect(menu.actionCampaignDetails.triggered, lambda: openLink(CAMPAIGN_PAGE))
    qconnect(menu.actionStopMonthlyUploads.triggered, stop)


def _offer_campaign(
    mw: AnkiQt, campaign: Campaign, profile: dict, due: int | None, *, manual: bool
) -> None:
    # The profile or its reminder can change while the network request is pending.
    if mw.pm.profile is not profile or profile.get(REMINDER, 0) != due:
        return
    if not mw.isEnabled() or mw._unload_profile_and_exit_pending:
        return
    if not manual and mw.state != "deckBrowser":
        return

    if not manual:
        from aqt import donation_transfer

        if not enrolled(profile):
            return
        if profile[CONSENT] != campaign.consent:
            stop_monthly(profile)
            mw.pm.save()
            return
        donation_transfer.prepare(mw, campaign, automatic=True, scheduled=True)
    else:
        _invite(mw, campaign)


def check_campaign(
    mw: AnkiQt, *, profile_ready: Future[None] | None = None, manual: bool = False
) -> None:
    # donation_transfer imports this module, so it is imported late.
    from aqt import donation_transfer

    profile = mw.pm.profile
    if profile is None:
        return
    if manual and donation_transfer.busy():
        tooltip(tr.qt_misc_campaign_upload_in_progress(), parent=mw)
        return
    due = profile.get(REMINDER, 0)
    if not manual and (
        not enrolled(profile)
        or due is None
        or due > int_time()
        or not donation_transfer.unmetered_connection()
    ):
        return

    def loaded(result: Future[Campaign | None]) -> None:
        campaign = result.result()
        if campaign is None:
            if manual and mw.pm.profile is profile:
                show_info(tr.qt_misc_campaign_unavailable(), parent=mw)
            return

        prompt = partial(_offer_campaign, mw, campaign, profile, due, manual=manual)
        if profile_ready is None:
            mw.progress.single_shot(0, prompt)
        else:
            # Both completions run on the UI thread.
            profile_ready.add_done_callback(
                lambda _: mw.progress.single_shot(0, prompt)
            )

    # A network check must not block the reviewer or collection operations.
    lookup = partial(
        _load_campaign,
        lambda: mw.pm.profile is profile and (manual or enrolled(profile)),
    )
    if manual:
        mw.taskman.with_progress(
            lookup, loaded, parent=mw, immediate=True, uses_collection=False
        )
    else:
        mw.taskman.run_in_background(lookup, loaded, uses_collection=False)


class CampaignDialog(QDialog):
    STOP_REMINDERS = 2

    def __init__(self, mw: AnkiQt, body: str, action: str) -> None:
        super().__init__(mw)
        self.mw = mw
        self.setWindowTitle(tr.qt_misc_campaign_title())
        self.setAttribute(Qt.WidgetAttribute.WA_DeleteOnClose)
        self.content = QVBoxLayout(self)
        self.instructions = QLabel(body)
        self.instructions.setWordWrap(True)
        self.instructions.setOpenExternalLinks(True)
        self.content.addWidget(self.instructions)
        self.buttons = QDialogButtonBox(self)
        role = QDialogButtonBox.ButtonRole
        self.proceed = self.buttons.addButton(action, role.AcceptRole)
        stop = self.buttons.addButton(tr.qt_misc_campaign_stop(), role.ActionRole)
        later = self.buttons.addButton(tr.qt_misc_campaign_later(), role.RejectRole)
        later.setDefault(True)
        qconnect(self.buttons.accepted, self.accept)
        qconnect(self.buttons.rejected, self.reject)
        qconnect(stop.clicked, lambda: self.done(self.STOP_REMINDERS))

    def ask(self) -> bool:
        self.content.addWidget(self.buttons)
        profile = self.mw.pm.profile
        result = self.exec()
        if self.mw.pm.profile is not profile:
            return False
        if result == QDialog.DialogCode.Accepted:
            return True
        if result == self.STOP_REMINDERS:
            stop_monthly(profile)
            profile[REMINDER] = None
        elif profile.get(REMINDER, 0) is not None:
            profile[REMINDER] = int_time() + 86_400
        self.mw.pm.save()
        return False


def _link(url: str, label: str) -> str:
    return f'<a href="{escape(url, quote=True)}">{escape(label)}</a>'


def _invite(mw: AnkiQt, campaign: Campaign) -> None:
    paragraphs = [
        escape(tr.qt_misc_campaign_invitation()),
        f"{escape(tr.qt_misc_campaign_publication())} "
        + _link(PUBLICATION_FAQ, tr.qt_misc_campaign_publication_faq()),
    ]
    if campaign.totals is not None:
        donors, reviews = campaign.totals
        paragraphs.append(
            escape(
                tr.qt_misc_campaign_status(
                    donors_formatted=QLocale().toString(donors),
                    reviews_formatted=QLocale().toString(reviews),
                )
            )
        )
    paragraphs.append(_link(CAMPAIGN_PAGE, tr.qt_misc_campaign_details()))
    paragraphs.append(_link(campaign.request_url, tr.qt_misc_campaign_file_request()))
    dialog = CampaignDialog(
        mw,
        f"<h2>{escape(tr.qt_misc_campaign_heading())}</h2><p>"
        + "</p><p>".join(paragraphs)
        + "</p>",
        tr.qt_misc_campaign_upload(),
    )
    dialog.setMinimumWidth(540)
    dialog.content.setContentsMargins(22, 18, 22, 16)
    dialog.content.setSpacing(12)

    group = QFrame()
    group.setObjectName("campaignSharing")
    group.setStyleSheet(
        "QFrame#campaignSharing { background: palette(alternate-base); border: 1px solid palette(mid); border-radius: 8px; }"
    )
    details = QVBoxLayout(group)
    details.setContentsMargins(14, 12, 14, 12)
    details.setSpacing(8)
    heading = QLabel(f"<b>{escape(tr.qt_misc_campaign_sharing())}</b>")
    details.addWidget(heading)
    summary = QLabel(tr.qt_misc_campaign_summary())
    summary.setWordWrap(True)
    details.addWidget(summary)
    sharing = QLabel()
    sharing.setObjectName("campaignSharingState")
    sharing.setTextFormat(Qt.TextFormat.PlainText)
    sharing.setWordWrap(True)
    details.addWidget(sharing)

    def show_sharing() -> None:
        sharing.setText(describe_sharing(mw.col, mw.pm.profile))

    def edit_sharing() -> None:
        if SharingDialog(mw, dialog).exec() == QDialog.DialogCode.Accepted:
            show_sharing()

    show_sharing()
    preferences = QPushButton(tr.qt_misc_campaign_preferences())
    details.addWidget(preferences, 0, Qt.AlignmentFlag.AlignLeft)
    qconnect(preferences.clicked, edit_sharing)
    disclosure = QLabel(tr.qt_misc_campaign_consent())
    disclosure.setObjectName("campaignDisclosure")
    disclosure.setWordWrap(True)
    details.addWidget(disclosure)
    dialog.content.addWidget(group)
    monthly = QCheckBox(tr.qt_misc_campaign_monthly())
    dialog.content.addWidget(monthly)
    help_text = QLabel(tr.qt_misc_campaign_monthly_help())
    help_text.setWordWrap(True)
    help_text.setContentsMargins(22, 0, 0, 0)
    dialog.content.addWidget(help_text)
    profile = mw.pm.profile
    monthly.setChecked(enrolled(profile) and profile[CONSENT] == campaign.consent)

    # Read the final choice before Qt deletes the dialog.
    automatic = monthly.isChecked()

    def choose(checked: bool) -> None:
        nonlocal automatic
        automatic = checked
        if not checked and mw.pm.profile is profile:
            stop_monthly(profile)
            mw.pm.save()

    qconnect(monthly.toggled, choose)
    if dialog.ask():
        if not automatic:
            stop_monthly(profile)
        from aqt import donation_transfer

        donation_transfer.prepare(mw, campaign, automatic=automatic)
