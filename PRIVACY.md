# Privacy

Last changed: 25 December 2026. This is for Shore, as downloaded from
[its page on GitHub](https://github.com/tarikokutan-debug/shore).

**In short:** Shore has no account, no advertising and no tracking. Its makers
receive nothing about you. What the app keeps stays on your PC.

## What the app uses on your PC

| What | What for | Kept |
|---|---|---|
| What you copy | the clipboard history | at most 200 items unless you choose another number, until you delete them |
| Which app is in front and which run behind it | screen time: names of apps and minutes | at most 14 days |
| Wi-Fi networks nearby, when you open their list | to show and join them. Windows counts this as your location and asks you first | not saved |
| What plays on your PC | the music tab | not saved |
| Notes, tasks, reminders and ready texts you write | to show them and remind you | until you delete them; reminders until a week after their time |
| The link of each calendar you follow | to show its events | until you remove it; the events are not saved |
| Files you put on the shelf | to drag them out again | only where they are, not the files |
| Screenshots you take, wallpapers you pick | to show and use them | until you delete them |
| The last things you opened from Search | to offer them again | the last 10 |

All of it is in the `data` folder beside the program, and so are your settings,
with the place you typed for the weather.

Ready texts, calendar links and copies from password managers are encrypted for
your Windows account, and you can leave those copies out. Everything else is in
ordinary files: don't keep the `data` folder where others can open it.

## What goes online

| Service | When | What it gets |
|---|---|---|
| [Open-Meteo](https://open-meteo.com) | once you typed a place for the weather | that place |
| [TCMB](https://www.tcmb.gov.tr), Turkey's central bank | with "Exchange rates" on, when you open Widgets or Start | a request for the day's rates |
| GitHub ([1](https://github.com/vyrx-dev/Wallpapers), [2](https://github.com/dharmx/walls)) | in the Wallpapers tab, and once a day with "Daily" on | a request for each picture shown |
| [Wikimedia Commons](https://commons.wikimedia.org) | after you say yes to a theme's photos; with both chosen, also when a missing one is due | a request for those photos |
| [LRCLIB](https://lrclib.net) | while music plays, with "Synced lyrics" on (off at first) | the song's title and artist |
| Your calendar's service (Google Calendar, Outlook, Todoist) | every half hour, once you pasted a calendar's link in Settings | a request for that calendar, by its link |
| Google | only when you pick "Search the web for …", in your browser | the words you typed |

Shore doesn't look for updates. As with any website, these services see your
internet address, and their own privacy rules apply. Nothing is sold or given to
anyone else.

## What you can do

- Switch off any tab in **Settings, Tabs**. Screen time stops with its tab; the
  clipboard history has its own switch in Settings.
- Delete single entries or everything in each tab, or delete the `data` folder.
- To remove Shore, quit it and delete its folder. Everything it kept goes with
  it, screenshots too: copy the ones you want to keep first.

## Questions

[Open an issue](https://github.com/tarikokutan-debug/shore/issues). Don't put anything private in it: everyone can read
it.
