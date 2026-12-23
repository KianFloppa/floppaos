// SPDX-License-Identifier: GPL-3.0-or-later
//! What the window shows while FloppaOS is prepared: which step runs, what is done, and how long it takes.

pub struct Step {
    pub name: &'static str,
    /// The messages of steps::prepare and download::get that belong to this step start like this
    says: &'static [&'static str],
    pub hint: &'static str,
    /// Is there a real percentage? Without one, no bar: a bar stuck at 0 looks broken.
    pub measured: bool,
}

pub const PREPARE: [Step; 6] = [
    Step { name: "Get FloppaOS", says: &["Downloading FloppaOS", "Checking FloppaOS"], measured: true,
           hint: "2 GB. How long depends on your internet." },
    Step { name: "Check the drive for errors", says: &["Checking the drive"], measured: false,
           hint: "Usually a few minutes. Nothing is changed yet." },
    Step { name: "Make room next to Windows", says: &["Making room"], measured: false,
           hint: "Windows is moving files out of the way. This can take 10 to 30 minutes and has no percentage. It is not frozen." },
    Step { name: "Create the new partitions", says: &["Making the FloppaOS partition", "Formatting"], measured: false,
           hint: "Usually under a minute." },
    Step { name: "Copy the installer", says: &["Copying"], measured: true, hint: "A few minutes." },
    Step { name: "Add it to the start menu", says: &["Adding"], measured: false, hint: "Only a moment." },
];

/// Which step a message belongs to. None: the message is not from preparing.
pub fn step_of(message: &str) -> Option<usize> {
    PREPARE.iter().position(|s| s.says.iter().any(|p| message.starts_with(p)))
}

pub fn time(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds} s"),
        _ => format!("{} min {:02} s", seconds / 60, seconds % 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_of_preparing_has_its_step() {
        let messages = ["Downloading FloppaOS", "Checking FloppaOS", "Checking the drive for errors. This can take a few minutes",
            "Making room next to Windows", "Making the FloppaOS partition", "Formatting the installer partition",
            "Copying the FloppaOS installer", "Adding the installer to the PC's start menu"];
        let found: Vec<_> = messages.iter().map(|m| step_of(m).unwrap()).collect();
        assert_eq!(found, [0, 0, 1, 2, 3, 3, 4, 5]);
        assert_eq!(step_of("Removing the partitions"), None);
        assert_eq!((time(5), time(65)), ("5 s".into(), "1 min 05 s".into()));
    }
}
