#[cfg(windows)]
use std::ffi::OsString;
#[cfg(windows)]
use std::path::Path;

#[cfg(windows)]
pub fn open_with_dialog(_parent: isize, _file: &Path) -> std::io::Result<bool> {
    Ok(false)
}

#[cfg(windows)]
pub fn open_with_info(_parent: isize, _file: &Path) -> (isize, Vec<u16>, u32) {
    (0, Vec::new(), 0)
}

#[cfg(windows)]
pub fn split_command_line(line: &str) -> Vec<OsString> {
    // The system parser's rules: the program name ends at its closing quote or at a blank, with
    // no backslash escapes; later words take `\"` for a quote and `""` for one inside quotes.
    let blank = |c: char| c == ' ' || c == '\t';
    let mut chars = line.trim_start_matches(blank).chars().peekable();
    let mut out = Vec::new();
    if chars.peek().is_none() {
        return out;
    }
    let mut program = String::new();
    if chars.peek() == Some(&'"') {
        chars.next();
        program.extend(chars.by_ref().take_while(|&c| c != '"'));
    } else {
        while let Some(&c) = chars.peek() {
            if blank(c) {
                break;
            }
            program.push(c);
            chars.next();
        }
    }
    out.push(OsString::from(program));
    loop {
        while chars.peek().is_some_and(|&c| blank(c)) {
            chars.next();
        }
        if chars.peek().is_none() {
            return out;
        }
        let mut word = String::new();
        let mut quoted = false;
        while let Some(&c) = chars.peek() {
            match c {
                '\\' => {
                    let mut slashes = 0;
                    while chars.peek() == Some(&'\\') {
                        slashes += 1;
                        chars.next();
                    }
                    if chars.peek() == Some(&'"') {
                        word.extend(std::iter::repeat_n('\\', slashes / 2));
                        if slashes % 2 == 1 {
                            word.push('"');
                            chars.next();
                        }
                    } else {
                        word.extend(std::iter::repeat_n('\\', slashes));
                    }
                }
                '"' => {
                    chars.next();
                    if quoted && chars.peek() == Some(&'"') {
                        word.push('"');
                        chars.next();
                    } else {
                        quoted = !quoted;
                    }
                }
                c if blank(c) && !quoted => break,
                c => {
                    word.push(c);
                    chars.next();
                }
            }
        }
        out.push(OsString::from(word));
    }
}
