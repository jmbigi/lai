from pkg import available, build
from pkg.handlers import EmailHandler, SmsHandler

import pytest


def test_available_sorted():
    assert available() == ["email", "sms"]


def test_build_lowercase():
    assert isinstance(build("email"), EmailHandler)


def test_build_case_insensitive():
    assert isinstance(build("EMAIL"), EmailHandler)
    assert isinstance(build("Sms"), SmsHandler)


def test_build_unknown_kind_raises_keyerror():
    with pytest.raises(KeyError):
        build("carrier-pigeon")


def test_handlers_do_not_share_state():
    first = build("email")
    second = build("email")
    first.handle("x")
    assert first.events == ["x"]
    assert second.events == []


def test_handle_returns_prefixed_and_records():
    handler = build("sms")
    assert handler.handle("hi") == "sms:hi"
    assert handler.events == ["hi"]
