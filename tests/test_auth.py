import io

import pytest

from shdntw import auth


@pytest.mark.parametrize("buf, key, ch, ctrl, want", [
    ("ab", "Return", None, False, ("ab", auth.SUBMIT)),
    ("ab", "KP_Enter", None, False, ("ab", auth.SUBMIT)),
    ("ab", "Escape", None, False, ("ab", auth.CANCEL)),
    ("ab", "BackSpace", None, False, ("a", auth.EDITED)),
    ("ab", "BackSpace", None, True, ("", auth.EDITED)),
    ("ab", "u", "u", True, ("", auth.EDITED)),
    ("ab", "c", "c", False, ("abc", auth.EDITED)),
    ("ab", "c", "c", True, ("ab", auth.IGNORED)),
    ("ab", "Shift_L", None, False, ("ab", auth.IGNORED)),
    ("ab", "Tab", "\t", False, ("ab", auth.IGNORED)),
])
def test_edit(buf, key, ch, ctrl, want):
    assert auth.edit(buf, key, ch, ctrl) == want


def conversation(lines, password="pw"):
    out = io.StringIO()
    ok = auth.helper_conversation(io.StringIO("".join(l + "\n" for l in lines)), out, password)
    return ok, out.getvalue()


def test_helper_conversation_success_answers_every_prompt():
    ok, sent = conversation(["PAM_TEXT_INFO hello", "PAM_PROMPT_ECHO_OFF Password:", "SUCCESS"])
    assert ok and sent == "pw\n"


def test_helper_conversation_failure_and_hangup():
    assert conversation(["PAM_PROMPT_ECHO_OFF Password:", "FAILURE"])[0] is False
    assert conversation(["PAM_PROMPT_ECHO_OFF Password:"])[0] is False     # stream ended


def test_polkit_check_without_helper_is_unavailable_not_wrong(monkeypatch):
    monkeypatch.setattr(auth, "HELPER_SOCKET", "/nonexistent/socket")
    monkeypatch.setattr(auth, "HELPERS", ("/nonexistent/helper",))
    with pytest.raises(auth.CheckUnavailable):
        auth.polkit_check("me", "cookie", "pw")


def test_polkit_check_talks_to_the_helper(tmp_path, monkeypatch):
    helper = tmp_path / "helper"
    helper.write_text("#!/bin/sh\nread cookie\necho PAM_PROMPT_ECHO_OFF Password:\nread pw\n"
                      "[ \"$cookie\" = c1 ] && [ \"$pw\" = right ] && echo SUCCESS || echo FAILURE\n")
    helper.chmod(0o755)
    monkeypatch.setattr(auth, "HELPER_SOCKET", "/nonexistent/socket")
    monkeypatch.setattr(auth, "HELPERS", (str(helper),))
    assert auth.polkit_check("me", "c1", "right") is True
    assert auth.polkit_check("me", "c1", "wrong") is False
