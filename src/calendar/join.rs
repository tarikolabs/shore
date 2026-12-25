//! The link to join an online meeting, found in what a calendar says about an
//! event. That text comes from others, and a click opens the link: so only
//! https links to the meeting pages known here are taken, nothing else.

/// Longer ones are no meeting's.
const LONGEST: usize = 2048;
const HTTPS: &str = "https://";

/// The first link in `text` that joins a meeting.
pub fn link_in(text: &str) -> Option<String> {
    // (ASCII only, so every place in it is the same as in `text`.)
    let lower = text.to_ascii_lowercase();
    lower.match_indices(HTTPS).find_map(|(at, _)| {
        let rest = &text[at..];
        let link = rest[..rest.find(ends_link).unwrap_or(rest.len())].trim_end_matches(['.', ',', ';', ')', ']', '!']);
        joins(link).then(|| link.to_string())
    })
}

fn ends_link(c: char) -> bool {
    !c.is_ascii_graphic() || matches!(c, '"' | '\'' | '<' | '>' | '\\' | '|' | '^' | '`' | '{' | '}')
}

/// Whether `link` is a meeting's own page at Teams, Zoom, Meet or Webex.
fn joins(link: &str) -> bool {
    if link.len() > LONGEST {
        return false;
    }
    let lower = link.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix(HTTPS) else { return false };
    let (host, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    // "https://teams.microsoft.com@elsewhere.com" goes elsewhere.
    if !host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
        return false;
    }
    let starts = |all: &[&str]| all.iter().any(|p| path.starts_with(p));
    let at = |site: &str| host == site || host.strip_suffix(site).is_some_and(|h| h.ends_with('.'));
    match host {
        // An invitation also links to its options and to help.
        "teams.microsoft.com" | "teams.cloud.microsoft" | "teams.live.com" | "teams.microsoft.us" => starts(&["/l/meetup-join/", "/meet/"]),
        // "/abc-defg-hij"
        "meet.google.com" => path.split(['/', '?', '#']).nth(1).is_some_and(|room| room.contains('-')),
        _ if at("zoom.us") => starts(&["/j/", "/w/", "/my/"]),
        _ if at("webex.com") => ["/meet/", "/join/", "/j.php"].iter().any(|p| path.contains(p)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEAMS: &str = "https://teams.microsoft.com/l/meetup-join/19%3ameeting_abc%40thread.v2/0?context=%7b%22Tid%22%3a%221%22%7d";

    #[test]
    fn the_meetings_link_is_found_among_the_others_of_an_invitation() {
        let text = format!("Help <https://aka.ms/JoinTeamsMeeting?omkt=tr-TR> Katılmak için: <{TEAMS}> Options https://teams.microsoft.com/meetingOptions/?x=1");
        assert_eq!(link_in(&text).as_deref(), Some(TEAMS));
        assert_eq!(link_in("Şimdi katılın: https://acme.zoom.us/j/123456?pwd=Ab1.").as_deref(), Some("https://acme.zoom.us/j/123456?pwd=Ab1"));
        for link in ["https://teams.microsoft.com/meet/123?p=x", "https://teams.live.com/meet/9", "https://meet.google.com/abc-defg-hij", "https://zoom.us/my/room", "https://acme.webex.com/acme/j.php?MTID=m1", "HTTPS://Zoom.us/j/1"] {
            assert_eq!(link_in(link).as_deref(), Some(link));
        }
    }

    #[test]
    fn nothing_but_a_known_meeting_page_is_ever_opened() {
        for bad in [
            "https://teams.microsoft.com@evil.example/l/meetup-join/1",
            "https://teams.microsoft.com.evil.example/l/meetup-join/1",
            "https://evilzoom.us/j/1",
            "https://zoom.us:8443/j/1",
            "https://evil.example/?u=https%3A%2F%2Fzoom.us/j/1",
            "http://zoom.us/j/1",
            "file:///C:/zoom.us/j/1",
            "https://zoom.us/pricing",
            "https://meet.google.com/",
            "https://aka.ms/JoinTeamsMeeting",
            "Toplantı odası 3",
            "https://",
            "",
        ] {
            assert_eq!(link_in(bad), None, "{bad}");
        }
        assert_eq!(link_in(&format!("https://zoom.us/j/{}", "1".repeat(LONGEST))), None);
    }
}
