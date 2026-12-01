# Copyright: Anki Software, LLC and contributors
# License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

"""Export, upload and bookkeeping for campaign donations.

Manual uploads show one TransferDialog from export to receipt. Scheduled
monthly uploads run without any dialog and fail quietly until several attempts
in a row have failed."""

from __future__ import annotations

import logging
import re
import shutil
from collections.abc import Callable
from copy import deepcopy
from enum import Enum, auto
from pathlib import Path
from typing import TYPE_CHECKING
from uuid import uuid4

from anki.utils import int_time
from aqt import gui_hooks
from aqt.donation_campaign import (
    AUTO_UPLOAD,
    COLLECTION_ID,
    CONSENT,
    RELAY_CONSENT,
    REMINDER,
    UPLOAD_BROKER,
    Campaign,
    CampaignDialog,
    enrolled,
)
from aqt.donation_sharing import (
    DISCLOSURE_VERSION,
    SHARED_DECKS,
    SHARING,
    SHARING_DISCLOSURE,
    Sharing,
    current_choices,
    current_deck_ids,
    export_campaign,
)
from aqt.errors import show_exception
from aqt.operations import QueryOp
from aqt.qt import (
    QDateTime,
    QDialog,
    QDialogButtonBox,
    QLabel,
    QLockFile,
    QNetworkInformation,
    QProgressBar,
    QVBoxLayout,
    qconnect,
)
from aqt.utils import show_info, tooltip, tr

if TYPE_CHECKING:
    from anki.collection import Collection
    from aqt.donation_upload import CampaignUpload
    from aqt.main import AnkiQt

MAX_DIRECT_BYTES = 150_000_000
ARCHIVE_FOLDER = ".anki-research-export"
FAILED_UPLOADS = "donationCampaignFailedUploads"
LAST_REVIEW = "donationCampaignLastReview"
# Scheduled uploads report a failure only once this many fail in a row.
FAILURES_BEFORE_NOTICE = 3

logger = logging.getLogger(__name__)
_active: Transfer | None = None


def busy() -> bool:
    return _active is not None


def _cancel_active() -> None:
    if _active is not None:
        _active.cancel()


def cancel_for_profile(profile: dict) -> None:
    if _active is not None and _active.profile is profile:
        _active.cancel()


def unmetered_connection() -> bool:
    feature = QNetworkInformation.Feature.Metered
    if not QNetworkInformation.loadBackendByFeatures(feature):
        return False
    network = QNetworkInformation.instance()
    return bool(network and network.supports(feature) and not network.isMetered())


class _Archive:
    """Only this process may use the profile's temporary research archive."""

    def __init__(self, collection_path: str) -> None:
        folder = Path(collection_path).resolve().parent
        self.directory = folder / ARCHIVE_FOLDER
        self.files = self.directory / "files"
        self.marker = self.files / ".anki-research-v1"
        self.path = self.files / "collection.colpkg"
        self.lock = QLockFile(str(folder / (ARCHIVE_FOLDER + ".lock")))
        self.lock.setStaleLockTime(0)

    def acquire(self) -> bool:
        return self.directory.resolve() == self.directory and self.lock.tryLock(0)

    def create(self) -> None:
        self._discard_files()
        self.directory.mkdir(mode=0o700, exist_ok=True)
        self.files.mkdir(mode=0o700, exist_ok=True)
        if self.files.resolve() != self.files or any(self.files.iterdir()):
            raise FileExistsError(self.files)
        self.marker.touch(exist_ok=False)

    def _discard_files(self) -> None:
        if (
            self.files.resolve() == self.files
            and self.marker.is_file()
            and not self.marker.is_symlink()
        ):
            # The Rust exporter can leave a partial package and an uncompressed
            # SQLite snapshot here when the process exits without unwinding.
            shutil.rmtree(self.files)

    def release(self) -> None:
        if not self.lock.isLocked():
            return
        try:
            self._discard_files()
            if (
                self.directory.resolve() == self.directory
                and self.directory.is_dir()
                and not any(self.directory.iterdir())
            ):
                self.directory.rmdir()
        except OSError as exc:
            logger.warning("Research archive cleanup failed (%s)", type(exc).__name__)
        finally:
            self.lock.unlock()


def cleanup_abandoned(collection_path: str) -> None:
    archive = _Archive(collection_path)
    if archive.directory.is_dir() and archive.acquire():
        archive.release()


# Closing the profile or quitting must not leave an upload running.
gui_hooks.profile_will_close.append(_cancel_active)


def _next_month() -> int:
    return QDateTime.currentDateTime().addMonths(1).toSecsSinceEpoch()


def _collection_id(col: Collection) -> str:
    value = col.get_config(COLLECTION_ID)
    if isinstance(value, str) and re.fullmatch(
        r"[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}", value
    ):
        return value
    value = str(uuid4())
    col.set_config(COLLECTION_ID, value)
    return value


def prepare(
    mw: AnkiQt, campaign: Campaign, *, automatic: bool, scheduled: bool = False
) -> None:
    if _active is not None:
        if not scheduled:
            tooltip(tr.qt_misc_campaign_upload_in_progress(), parent=mw)
        return
    profile = mw.pm.profile
    if scheduled and (
        not enrolled(profile)
        or profile[CONSENT] != campaign.consent
        or not unmetered_connection()
    ):
        return
    newest = mw.col.db.scalar("select max(id) from revlog") or 0
    if scheduled and profile.get(LAST_REVIEW) == newest:
        # Nothing new to learn from since the last donation.
        logger.info("Skipping the monthly campaign upload: no new reviews")
        profile[REMINDER] = _next_month()
        mw.pm.save()
        return
    archive = _Archive(mw.col.path)
    if not archive.acquire():
        if not scheduled:
            show_info(tr.qt_misc_campaign_upload_in_progress(), parent=mw)
        return
    try:
        archive.create()
    except OSError as exc:
        archive.release()
        if not scheduled:
            show_exception(parent=mw, exception=exc)
        return
    transfer = Transfer(
        mw, newest, campaign, archive, automatic=automatic, scheduled=scheduled
    )
    try:
        transfer.start()
    except Exception as exc:
        transfer._export_failed(exc)


def _export(
    mw: AnkiQt,
    path: Path,
    choices: Sharing,
    deck_ids: list[int],
    collection_id: str,
    on_success: Callable[[], None],
    on_failure: Callable[[Exception], None],
) -> None:
    # No progress window: manual uploads show their own dialog, and scheduled
    # uploads stay in the background. The export still holds the collection.
    QueryOp(
        parent=mw,
        op=lambda col: export_campaign(
            col, str(path), choices, deck_ids, collection_id
        ),
        success=lambda _: on_success(),
    ).failure(on_failure).run_in_background()


def _upload(
    path: Path, collection_id: str, can_send: Callable[[], bool]
) -> CampaignUpload:
    from aqt.donation_upload import CampaignUpload

    return CampaignUpload(
        path,
        UPLOAD_BROKER,
        {"X-Collection-ID": collection_id},
        MAX_DIRECT_BYTES,
        can_send,
    )


class TransferDialog(QDialog):
    """Progress of a manual upload, from export to receipt."""

    def __init__(self, mw: AnkiQt) -> None:
        super().__init__(mw)
        self.setWindowTitle(tr.qt_misc_campaign_title())
        self.setMinimumWidth(420)
        layout = QVBoxLayout(self)
        self.label = QLabel(tr.qt_misc_campaign_preparing())
        self.label.setWordWrap(True)
        layout.addWidget(self.label)
        self.bar = QProgressBar()
        self.bar.setRange(0, 0)
        # Some native styles omit the progress bar's text. Show it in the label.
        self.bar.setTextVisible(False)
        layout.addWidget(self.bar)
        self.buttons = QDialogButtonBox(QDialogButtonBox.StandardButton.Cancel)
        qconnect(self.buttons.rejected, self.reject)
        layout.addWidget(self.buttons)

    def show_progress(self, percent: int) -> None:
        self.bar.setRange(0, 100)
        self.bar.setValue(percent)
        self.label.setText(
            tr.qt_misc_campaign_waiting_for_receipt()
            if percent == 100
            else tr.qt_misc_campaign_uploading(percent=percent)
        )


class _UploadMode(Enum):
    ONE_TIME = auto()
    ENROLL_MONTHLY = auto()
    KEEP_MONTHLY = auto()
    SCHEDULED = auto()


class Transfer:
    def __init__(
        self,
        mw: AnkiQt,
        newest_review: int,
        campaign: Campaign,
        archive: _Archive,
        *,
        automatic: bool,
        scheduled: bool,
    ) -> None:
        self.mw = mw
        self.profile = mw.pm.profile
        self.newest_review = newest_review
        self.consent = campaign.consent
        if scheduled:
            self._mode = _UploadMode.SCHEDULED
        elif not automatic:
            self._mode = _UploadMode.ONE_TIME
        elif enrolled(self.profile) and self.profile[CONSENT] == self.consent:
            self._mode = _UploadMode.KEEP_MONTHLY
        else:
            self._mode = _UploadMode.ENROLL_MONTHLY
        self.archive = archive
        self.path = archive.path
        self.exporting = False
        self.upload: CampaignUpload | None = None
        self.dialog: TransferDialog | None = None

    @property
    def scheduled(self) -> bool:
        return self._mode is _UploadMode.SCHEDULED

    def start(self) -> None:
        global _active
        _active = self
        profile = self.profile
        # Defer another attempt if export fails or the app quits mid-transfer.
        if profile.get(REMINDER, 0) is not None:
            profile[REMINDER] = int_time() + 86_400
        self.choices = current_choices(self.mw.col.models.all(), profile)
        self.deck_ids = sorted(
            current_deck_ids(
                self.mw.col.decks.all_names_and_ids(include_filtered=False),
                profile.get(SHARED_DECKS),
            )
        )
        # Keep the exported selections independent of edits in the active profile.
        profile[SHARED_DECKS] = self.deck_ids.copy()
        profile[SHARING] = deepcopy(self.choices)
        profile[SHARING_DISCLOSURE] = DISCLOSURE_VERSION
        self.mw.pm.save()
        self.collection_id = _collection_id(self.mw.col)
        if not self.scheduled:
            self.dialog = TransferDialog(self.mw)
            # Cancelling keeps the one-day reminder set above, like "Later".
            qconnect(self.dialog.rejected, self.cancel)
            self.dialog.open()
        self.exporting = True
        _export(
            self.mw,
            self.path,
            self.choices,
            self.deck_ids,
            self.collection_id,
            self._exported,
            self._export_failed,
        )

    def _close(self) -> None:
        global _active
        if _active is self:
            _active = None
        if self.upload is not None:
            # Release the archive before removing its directory.
            self.upload.stop()
        if self.dialog is not None:
            dialog, self.dialog = self.dialog, None
            if dialog.isVisible():
                dialog.accept()
            dialog.deleteLater()
        if not self.exporting:
            self.archive.release()

    def cancel(self) -> None:
        if _active is self:
            # A running export cannot be interrupted. Its callback removes the
            # directory once the export ends.
            self._close()

    def _export_failed(self, exc: Exception) -> None:
        self.exporting = False
        if _active is not self:
            self.archive.release()
            return
        logger.warning("Campaign export failed (%s)", type(exc).__name__)
        self._finish(False)
        if not self.scheduled and self.mw.pm.profile is self.profile:
            show_exception(parent=self.mw, exception=exc)

    def _can_send(self) -> bool:
        profile = self.profile
        if _active is not self or self.mw.pm.profile is not profile:
            return False
        if self._mode in (_UploadMode.SCHEDULED, _UploadMode.KEEP_MONTHLY) and (
            not enrolled(profile) or profile[CONSENT] != self.consent
        ):
            return False
        return (
            profile.get(SHARED_DECKS) == self.deck_ids
            and profile.get(SHARING_DISCLOSURE) == DISCLOSURE_VERSION
            and profile.get(SHARING) == self.choices
        )

    def _exported(self) -> None:
        self.exporting = False
        if not self._can_send():
            self._close()
            return
        try:
            large = self.path.stat().st_size > MAX_DIRECT_BYTES
        except OSError as exc:
            self._export_failed(exc)
            return
        if self.scheduled and (large or not unmetered_connection()):
            self._close()
            return
        if large:
            # A large manual upload asks separately each time it uses the relay.
            consent = CampaignDialog(
                self.mw,
                tr.qt_misc_campaign_large_monthly_consent(),
                tr.qt_misc_campaign_upload(),
            ).ask()
            # Profile actions can run while the confirmation dialog is open.
            if not consent or not self._can_send():
                self._close()
                return
        self.upload = _upload(self.path, self.collection_id, self._can_send)
        if self.dialog is not None:
            self.dialog.show_progress(0)
            qconnect(self.upload.progress, self.dialog.show_progress)
        qconnect(
            self.upload.done,
            lambda code: self._finish(code == QDialog.DialogCode.Accepted),
        )
        self.upload.start()

    def _record_receipt(self) -> None:
        profile = self.profile
        enrolling = self._mode is _UploadMode.ENROLL_MONTHLY
        if enrolling:
            profile[AUTO_UPLOAD] = True
            profile[CONSENT] = self.consent.copy()
        profile.pop(RELAY_CONSENT, None)
        if enrolling or profile.get(REMINDER, 0) is not None:
            profile[REMINDER] = _next_month()
        profile[LAST_REVIEW] = self.newest_review
        profile.pop(FAILED_UPLOADS, None)
        self.mw.pm.save()

    def _finish(self, success: bool) -> None:
        if _active is not self:
            return
        if self.upload is not None and not self._can_send():
            self._close()
            return
        self._close()
        profile = self.profile
        if self.mw.pm.profile is not profile:
            return
        if success:
            self._record_receipt()
            if self.scheduled:
                tooltip(tr.qt_misc_campaign_thanks(), period=8000, parent=self.mw)
            else:
                show_info(tr.qt_misc_campaign_thanks(), parent=self.mw)
            return
        if not self.scheduled:
            if self.upload is not None:
                show_info(tr.qt_misc_campaign_upload_failed(), parent=self.mw)
            return
        # The reminder set in start() retries tomorrow.
        failures = profile.get(FAILED_UPLOADS, 0) + 1
        logger.warning("Scheduled campaign upload failed (%d in a row)", failures)
        if failures < FAILURES_BEFORE_NOTICE:
            profile[FAILED_UPLOADS] = failures
            self.mw.pm.save()
            return
        profile.pop(FAILED_UPLOADS, None)
        self.mw.pm.save()
        show_info(tr.qt_misc_campaign_upload_failed(), parent=self.mw)
