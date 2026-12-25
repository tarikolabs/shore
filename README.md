<div align="center">

<img src="docs/shore/simge.png" width="96" alt="Shore's icon">

# Shore

**An island, a dock and a Start menu for Windows 11, inspired by the coast.**

### [⬇ Download Shore (portable zip)](https://github.com/tarikokutan-debug/shore/releases/latest/download/Shore-x64.zip)

Nothing to install: unzip and run. [All releases](https://github.com/tarikokutan-debug/shore/releases)

</div>

<img src="docs/shore/island.jpg" width="820" alt="The Today section: agenda, calendar and a city photo, with the dock below">

<img src="docs/shore/start.jpg" width="820" alt="Start: search, apps, a city photo, recent documents and the next meeting">

Shore's own drawing code makes these pictures, with made-up content; the photo
behind them is [New York-5985](https://commons.wikimedia.org/wiki/File:New_York-5985_(30592508034).jpg)
by amberapparently ([CC BY 2.0](https://creativecommons.org/licenses/by/2.0/)),
which is also built into Shore.

## What it does

- **A floating island.** It sits at the top of the screen, clear of the edges.
  The sections below it are named: Today, Apps, Tools, Clipboard, Cities,
  Controls.
- **City themes.** New York, London, Istanbul, Paris, Tokyo, Hong Kong, Seoul,
  Singapore, Moscow, Barcelona and the New Year. Each has its own skyline and
  colours.
- **A desktop that follows the day.** Every theme has a day photo and a night
  photo. When you pick a theme, Shore asks whether you want them on the desktop:
  both, changing by themselves in the morning and in the evening, or only one.
  Say "Not now" and your desktop stays as it is. Your own wallpaper is one click
  away.
- **A dock with a skyline.** Start and your apps on the left, the tray and the
  clock on the right, and a city along the top edge. In Settings, Appearance you
  choose the classic straight dock instead, or any city with the colours of any
  theme. It takes the place of Windows' taskbar, which comes back when Shore
  closes. You can switch it off in Settings.
- **Its own Start.** The dock's Start button opens it, ready to type in. The
  Windows key still opens Windows' own Start.
- **Search that answers.** It finds apps, documents, Windows settings and
  Shore's own sections. It also calculates and converts: `1250.5*2`,
  `1500+20%`, `10 inch cm`. A click copies the result.
- **Cities.** 106 real city photos, and another one in Today and in Start every
  day.
- **Made for Turkey, too.** Shore speaks Turkish and knows Turkey's public
  holidays; it checks IBANs, tax and identity numbers in your ready texts. In
  Turkish it also works out VAT and links to official sites. Exchange rates and prayer times can be switched on in Settings. The times are
  worked out on your PC and may differ from the official ones by a few minutes.

<img src="docs/shore/themes.jpg" width="820" alt="The docks of the eleven city themes, one under the other">
<img src="docs/shore/cities.jpg" width="820" alt="The Cities section, with photos of the city themes">
<img src="docs/shore/widgets.jpg" width="820" alt="Weather, drives, exchange rates, prayer times and a timer">
<img src="docs/shore/ready-texts.jpg" width="820" alt="Ready texts: an IBAN and a tax number whose digits are checked">

## Getting started

1. Download [Shore-x64.zip](https://github.com/tarikokutan-debug/shore/releases/latest/download/Shore-x64.zip)
   and unzip it.
2. Put the `Shore` folder somewhere it can stay, such as Documents.
3. If Ada or PixelPerch is running, close it: they can't run beside Shore.
4. Run `Shore.exe`.

You need Windows 11. The program isn't signed, so Windows may show a warning. If
it doesn't run on a work PC, ask your IT team.

**To update,** unzip the new version into a new folder and run its `Shore.exe`.
The old one closes, and your settings, notes and pinned apps are copied over; the
old folder is left alone. Shore doesn't update itself.

## Your data

- No account, no ads, no tracking. Everything Shore keeps is in the `data` folder
  beside the program.
- Ready texts, calendar links and text copied from password managers are
  **encrypted** for your Windows account.
- The rest of the clipboard history, notes, tasks, reminders, recent searches and
  screen time are **not encrypted**. Don't keep the `data` folder on a network
  drive or anywhere others can open it.

Shore goes online only for these:

| Service | When | What is sent |
|---|---|---|
| Open-Meteo | if you typed a place for the weather | the place's name and position |
| TCMB (Turkey's central bank) | with "Exchange rates" on, when you open Widgets or Start | only the request for the day's rates |
| GitHub | in the Wallpapers tab, and with "Daily" on | the request for the pictures shown |
| Wikimedia Commons | after you say yes to a theme's photos; with both chosen, also when a missing one is due | the request for those photos |
| LRCLIB | if you switched lyrics on | the song's and the artist's name |
| Your calendar's service | if you added its link, every half hour | the request for that calendar |
| Google | when you choose "Search the web" | the words you typed |

## Source and licence

Shore began with the code of Ada, which was made from Rover1218's
[PixelPerch](https://github.com/Rover1218/PixelPerch). It is not an official
version of PixelPerch. The [MIT licence](LICENSE) applies to the code.

The wallpapers were chosen from
[vyrx-dev/Wallpapers](https://github.com/vyrx-dev/Wallpapers) and
[dharmx/walls](https://github.com/dharmx/walls). This repository and the program
hold no copies of them, only their addresses; Shore fetches one when it is shown.
They belong to their artists and photographers, and the collections name no
licence, so use them for your own desktop only. Is one of them yours and you don't
want it listed? [Open an issue](https://github.com/tarikokutan-debug/shore/issues)
and it goes.

The themes' photos come from Wikimedia Commons and are cropped to your screen. The
pictures on this page show some of them, made smaller:

| Theme | Day | Night |
|---|---|---|
| New York | [King of Hearts](https://commons.wikimedia.org/wiki/File:Lower_Manhattan_from_Jersey_City_July_2014_002.jpg), [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/), built into Shore | [Superbass](https://commons.wikimedia.org/wiki/File:2024-11-17-Lower_Manhattan-0593.jpg), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) |
| London | [Colin](https://commons.wikimedia.org/wiki/File:Tower_Bridge_from_London_City_Hall_2015.jpg), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) | [mattbuck](https://commons.wikimedia.org/wiki/File:London_MMB_%C2%BB2J1_Tower_Bridge.jpg), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) |
| Istanbul | [Till Niermann](https://commons.wikimedia.org/wiki/File:New_Mosque%2C_Istanbul%2C_from_Bosphorus.jpg), [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) | [Diego Delso](https://commons.wikimedia.org/wiki/File:Mezquita_de_Solim%C3%A1n%2C_Estambul%2C_Turqu%C3%ADa%2C_2024-09-28%2C_DD_147-149_HDR.jpg), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) |
| Paris | [Wolfgang Moroder](https://commons.wikimedia.org/wiki/File:Seine_et_Mus%C3%A9e_du_Louvre_Paris.jpg), [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) | [DXR](https://commons.wikimedia.org/wiki/File:Notre-Dame_de_Paris_and_%C3%8Ele_de_la_Cit%C3%A9_at_dusk_140516_1.jpg), [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) |
| Tokyo | [Basile Morin](https://commons.wikimedia.org/wiki/File:Shinjuku_Gyoen_National_Garden_and_NTT_DoCoMo_Yoyogi_Building%2C_Tokyo%2C_Japan.jpg), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) | [David Kernan](https://commons.wikimedia.org/wiki/File:Tokyo_Tower%2C_Minato_City.jpg), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| Hong Kong | [Arne Müseler](https://commons.wikimedia.org/wiki/File:Duck_ling_ship_hong_kong.jpg), [CC BY-SA 3.0 DE](https://creativecommons.org/licenses/by-sa/3.0/de/) | [Diego Delso](https://commons.wikimedia.org/wiki/File:Vista_del_Puerto_de_Victoria_desde_Sky100%2C_Hong_Kong%2C_2013-08-09%2C_DD_11.JPG), [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) |
| Seoul | [Frank Schulenburg](https://commons.wikimedia.org/wiki/File:Gyeonghoeru_%28Royal_Banquet_Hall%29_at_Gyeongbokgung_Palace%2C_Seoul.jpg), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) | [Takipoint123](https://commons.wikimedia.org/wiki/File:Seoul_night_skyline_2018.jpg), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) |
| Singapore | [Basile Morin](https://commons.wikimedia.org/wiki/File:ArtScience_Museum%2C_Marina_Bay_Sands%2C_Singapore.jpg), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) | [CEphoto, Uwe Aranas](https://commons.wikimedia.org/wiki/File:Marina-Bay_Singapore_Firework-launching-CNY-2015-03.jpg), [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) |
| Moscow | [Юрий Д.К.](https://commons.wikimedia.org/wiki/File:Moscow_-_2025_-_View_from_the_Patriarchal_Bridge2.jpg), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | [Andrey Korzun](https://commons.wikimedia.org/wiki/File:Moscow_Kremlin_and_Bolshoy_Kamenny_Bridge_late_evening_01.JPG), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) |
| Barcelona | [Isiwal](https://commons.wikimedia.org/wiki/File:Barcelona_parc_G%C3%BCell_la_placa_2013_04.jpg), [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/) | [Jorge Franganillo](https://commons.wikimedia.org/wiki/File:Barcelona_%2852743501731%29.jpg), [CC BY 2.0](https://creativecommons.org/licenses/by/2.0/) |
| New Year | [Tero Laakso](https://commons.wikimedia.org/wiki/File:Snowy_winter_landscape_-_Riisitunturi_National_Park_-_Posio%2C_Finland_-_14_March_2016.jpg), [CC BY-SA 2.0](https://creativecommons.org/licenses/by-sa/2.0/) | [Andreas Weith](https://commons.wikimedia.org/wiki/File:Fireworks_on_New_Year%27s_Eve_in_a_small_Swabian_village_%281%29%2C_brightened.jpg), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) |

Notes for developers are in [CLAUDE.md](CLAUDE.md). The other documents in `docs`
come from the original project and describe PixelPerch.
