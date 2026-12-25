//! Knows whether the program in front, or the field with the cursor, asks for a password.

use port::os;

/// Parts of the desktop that come forward between programs.
const SHELL: [&str; 6] = ["gnome-shell", "plasmashell", "xfce4-panel", "finder", "dock", "loginwindow"];

pub fn is_shell(app: &str) -> bool {
    SHELL.contains(&app)
}

/// Programs that ask for a password or a permission.
pub const SIGN_IN: [&str; 8] = [
    "polkit-gnome-authentication-agent-1",
    "polkit-kde-authentication-agent-1",
    "gcr-prompter",
    "pinentry",
    "pinentry-gtk-2",
    "pinentry-qt",
    "securityagent",
    "loginwindow",
];

/// Whether what is typed here must stay private, even while no password field has the cursor.
pub fn is_sign_in(app: &str) -> bool {
    SIGN_IN.contains(&app)
}

pub fn in_password() -> bool {
    os::in_password()
}

pub struct PasswordWatch;

impl PasswordWatch {
    pub fn start() -> PasswordWatch {
        os::watch_passwords(true);
        PasswordWatch
    }
}

impl Drop for PasswordWatch {
    fn drop(&mut self) {
        os::watch_passwords(false);
    }
}
