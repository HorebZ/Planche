use super::*;

#[test]
fn linux_clipboard_uses_the_session_protocol() {
    let wayland = linux_command(true);
    let x11 = linux_command(false);

    assert_eq!(wayland.get_program(), "wl-copy");
    assert_eq!(
        wayland.get_args().collect::<Vec<_>>(),
        ["--type", "text/plain;charset=utf-8"]
    );
    assert_eq!(x11.get_program(), "xclip");
    assert_eq!(
        x11.get_args().collect::<Vec<_>>(),
        ["-selection", "clipboard", "-in"]
    );
}

#[test]
fn clipboard_passes_text_as_data_and_reports_command_failures() {
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("copied");
    let text = "ABCD-EFGH\n$(exit 1) — texte";
    let mut command = Command::new("sh");
    command
        .args(["-c", "cat > \"$1\"", "clipboard-test"])
        .arg(&output);

    copy_with(&mut command, text).unwrap();

    assert_eq!(std::fs::read_to_string(output).unwrap(), text);
    assert!(
        copy_with(
            Command::new("sh").args(["-c", "cat >/dev/null; exit 1"]),
            text
        )
        .is_err()
    );
    assert!(copy_with(&mut Command::new(directory.path().join("missing")), text).is_err());
}
