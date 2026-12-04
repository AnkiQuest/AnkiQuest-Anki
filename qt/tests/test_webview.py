# Copyright: Anki Software, LLC and contributors
# License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

<<<<<<< HEAD
from typing import Iterator, cast
=======
from __future__ import annotations

from collections.abc import Iterator
from typing import cast
>>>>>>> e2661f27b8d32a3e23bfdec574280b2d57ad7183
from unittest.mock import MagicMock

import pytest
from pytest_mock import MockerFixture

<<<<<<< HEAD
from aqt.qt import QMessageBox, Qt, QWidget
from aqt.webview import AnkiWebPage, _js_dialog
=======
from anki.collection import OpChanges
from aqt.qt import QMessageBox, Qt, QWebEngineUrlRequestInfo, QWidget
from aqt.webview import AnkiWebPage, AnkiWebView, AuthInterceptor, _js_dialog

ResourceType = QWebEngineUrlRequestInfo.ResourceType
>>>>>>> e2661f27b8d32a3e23bfdec574280b2d57ad7183


@pytest.fixture
def page() -> AnkiWebPage:
    page = cast(AnkiWebPage, MagicMock(spec=AnkiWebPage))
    return page


@pytest.fixture
def mw(mocker: MockerFixture, qapp) -> Iterator[MagicMock]:
    mw = mocker.patch("aqt.mw")
    window = QWidget()
    mw.app.activeWindow.return_value = window
    yield mw
    window.deleteLater()


def test_js_dialog_shows_markup_as_literal_text(mw) -> None:
    dialog = _js_dialog(
        "<b>foobar</b>", QMessageBox.StandardButton.Ok, QMessageBox.Icon.Information
    )
    assert dialog.textFormat() == Qt.TextFormat.PlainText


def test_alert_and_confirm_use_js_dialog(
    mocker: MockerFixture, mw, page: AnkiWebPage
) -> None:
<<<<<<< HEAD
=======
    from aqt import mediasrv, webview

    monkeypatch.setattr(webview, "_is_internal_url", lambda _: internal)
    request = MagicMock()
    request.resourceType.return_value = resource_type
    request.requestMethod.return_value = method

    AuthInterceptor(api_enabled=enabled).interceptRequest(request)

    if authorized:
        request.setHttpHeader.assert_called_once_with(
            b"Authorization", f"Bearer {mediasrv._APIKEY}".encode("utf-8")
        )
    else:
        request.setHttpHeader.assert_not_called()


@pytest.fixture
def page() -> AnkiWebPage:
    return cast(AnkiWebPage, MagicMock(spec=AnkiWebPage))


@pytest.fixture
def mw(mocker: MockerFixture, qapp) -> Iterator[MagicMock]:
    mw = mocker.patch("aqt.mw")
    window = QWidget()
    mw.app.activeWindow.return_value = window
    yield mw
    window.deleteLater()


def test_js_dialog_shows_markup_as_literal_text(mw) -> None:
    dialog = _js_dialog(
        "<b>foobar</b>", QMessageBox.StandardButton.Ok, QMessageBox.Icon.Information
    )
    assert dialog.textFormat() == Qt.TextFormat.PlainText


def test_alert_and_confirm_use_js_dialog(
    mocker: MockerFixture, mw, page: AnkiWebPage
) -> None:
>>>>>>> e2661f27b8d32a3e23bfdec574280b2d57ad7183
    mocker.patch.object(QMessageBox, "exec")
    js_dialog = mocker.patch("aqt.webview._js_dialog")
    AnkiWebPage.javaScriptAlert(page, None, "foobar")
    js_dialog.assert_called_once()
    js_dialog.reset_mock()
    AnkiWebPage.javaScriptConfirm(page, None, "foobar")
    js_dialog.assert_called_once()
