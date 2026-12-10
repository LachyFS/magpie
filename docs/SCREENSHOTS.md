# Screenshots and demo media

## README screenshots

The README screenshots are captures of the running app's browser build, which shares its interface code with the desktop app. They are not interface mockups and contain no user data.

They were taken with Playwright in Chromium at a 1280×800 viewport and 2× device scale, then downscaled to 1280×800. The demo library started empty: boards were created and renamed, photos were imported through the file picker, and menus were opened with pointer input.

To retake them, build and serve the site (see "In the browser" in the README), open it in a fresh browser profile, and repeat those steps:

1. Rename the first board to **Field notes** and import its nine photos. Add **Studio references** (five photos), **Type specimens** (three photos), and an empty **Colour** board.
2. `canvas.png`: Field notes with the centre image selected.
3. `boards.png`: the **⋯** menu open on Studio references.
4. `zoom.png`: the zoom menu open.
5. `empty.png`: the empty Colour board.

These photographs are from [Picsum Photos](https://picsum.photos), which serves Unsplash images under the [Unsplash License](https://unsplash.com/license):

- [Zwaddi](https://unsplash.com/photos/YvYBOSiBJE8)
- [Joeri Römer](https://unsplash.com/photos/Xne1N4yZuOY)
- [Yoni Kaplan-Nadel](https://unsplash.com/photos/iJnZwLBOB1I)
- [Jerry Adney](https://unsplash.com/photos/_WiFMBRT7Aw)
- [Dillon McIntosh](https://unsplash.com/photos/SlGVAKyP20U)
- [Go Wild](https://unsplash.com/photos/V0yAek6BgGk)
- [Danka & Peter](https://unsplash.com/photos/tvicgTdh7Fg)
- [Peter Besser](https://unsplash.com/photos/gq4kE8KRP8c)
- [Matteo Minelli](https://unsplash.com/photos/hlnucYOsL-c)
- [Shyamanta Baruah](https://unsplash.com/photos/aeVA-j1y2BY)
- [Vadim Sherbakov](https://unsplash.com/photos/osSryggkso4)
- [Craig Garner](https://unsplash.com/photos/YoadQb46v6k)
- [koichi nakajima](https://unsplash.com/photos/HFbRnCjWHsk)
- [Galymzhan Abdugalimov](https://unsplash.com/photos/ICW6QYOcdlg)
- [Alejandro Escamilla](https://unsplash.com/photos/cZhUxIQjILg)
- [Paul Evans](https://unsplash.com/photos/CtkDsu4w-Rs)
- [Rodrigo Melo](https://unsplash.com/photos/eG3k60PrTGY)

## Native Linux captures

`scripts/capture_screenshots.py` captures the same views from the native Linux app in an isolated X server. It needs the same Xvfb, xdotool, Python Xlib, and Pillow dependencies as the smoke test. After building, run:

```sh
python3 scripts/capture_screenshots.py
```

It writes to `docs/screenshots/` and downloads three demo photographs under the [Unsplash License](https://unsplash.com/license). Set `MAGPIE_DEMO_PHOTOS` to a folder containing `forest.jpg`, `lake.jpg`, and `mountain.jpg` to work offline.

- [Forest photograph](https://images.unsplash.com/photo-1441974231531-c6227db76b6e)
- [Alpine lake photograph](https://images.unsplash.com/photo-1493246507139-91e8fad9978e)
- [Night mountain photograph](https://images.unsplash.com/photo-1519681393784-d120267933ba)

## Download page video

`web/media/hero.mp4` is a frame-by-frame capture of the browser build with 84 photos on one board, while the camera pans and zooms on a seamless 17.5-second loop. It is encoded as H.264 at 1440×900 (CRF 29) with no audio. `hero-poster.jpg` is its first frame. The photos come from Picsum Photos under the [Unsplash License](https://unsplash.com/license):

<details>
<summary>Photographers</summary>

- [Pawel Kadysz](https://unsplash.com/photos/CuFYW1c97w8)
- [Ireneuilia](https://unsplash.com/photos/knYQ6arClBE)
- [Daniel Ebersole](https://unsplash.com/photos/Q14J2k8VE3U)
- [Tim de Groot](https://unsplash.com/photos/M_eB1UjE0do)
- [Alejandro Escamilla](https://unsplash.com/photos/Iuq0EL4EINY)
- [How-Soon Ngu](https://unsplash.com/photos/7Vz3DtQDT3Q)
- [Christopher Sardegna](https://unsplash.com/photos/iRyGmA_no2Q)
- [Austin Neill](https://unsplash.com/photos/erTjj730fMk)
- [Zwaddi](https://unsplash.com/photos/YvYBOSiBJE8)
- [Joeri Römer](https://unsplash.com/photos/Xne1N4yZuOY)
- [Yoni Kaplan-Nadel](https://unsplash.com/photos/iJnZwLBOB1I)
- [Florian Klauer](https://unsplash.com/photos/GG0jOrmwqtw)
- [Rula Sibai](https://unsplash.com/photos/QbkGwv3xtmQ)
- [Alejandro Escamilla](https://unsplash.com/photos/du_OrQAA4r0)
- [Shane Colella](https://unsplash.com/photos/znM0ujn2RUA)
- [Marcin Czerwinski](https://unsplash.com/photos/rf-0DQu5M6Y)
- [Mark Doda](https://unsplash.com/photos/tS9hJOnmKK8)
- [Shyamanta Baruah](https://unsplash.com/photos/aeVA-j1y2BY)
- [Isaak Dury](https://unsplash.com/photos/YhZbnxqtooM)
- [Vadim Sherbakov](https://unsplash.com/photos/osSryggkso4)
- [Thom](https://unsplash.com/photos/Zdcq3iKly6g)
- [Anton Sulsky](https://unsplash.com/photos/fj0tFloTPGQ)
- [Jerry Adney](https://unsplash.com/photos/_WiFMBRT7Aw)
- [Linh Nguyen](https://unsplash.com/photos/oFAVqfTSby8)
- [Christopher Sardegna](https://unsplash.com/photos/R1E6x8U83Ho)
- [Dorothy Lin](https://unsplash.com/photos/OokBLPrkCNk)
- [Angelina Odemchuk](https://unsplash.com/photos/lp0IFw6YqZg)
- [Dyaa Eldin Moustafa](https://unsplash.com/photos/mR_HR8NZwg8)
- [müllermarc](https://unsplash.com/photos/k7bQqdUf954)
- [Romain Briaux](https://unsplash.com/photos/yD3PXDV7Sjc)
- [Thanun Buranapong](https://unsplash.com/photos/JbeBraLha7U)
- [Diogo Tavares](https://unsplash.com/photos/PFZTiiJnjag)
- [Craig Garner](https://unsplash.com/photos/YoadQb46v6k)
- [Alexander Shustov](https://unsplash.com/photos/SITaCHf7jjg)
- [Alejandro Escamilla](https://unsplash.com/photos/cZhUxIQjILg)
- [Chloe Benko-Prieur](https://unsplash.com/photos/ti4uz330CwU)
- [Christopher Sardegna](https://unsplash.com/photos/uDUiRS8YroY)
- [Barcelona](https://unsplash.com/photos/muC_6gTMLR4)
- [Buzo Jesús](https://unsplash.com/photos/pHM4a_RZSLE)
- [Margaret Barley](https://unsplash.com/photos/Qo51KwK1dKg)
- [koichi nakajima](https://unsplash.com/photos/HFbRnCjWHsk)
- [Oleg Chursin](https://unsplash.com/photos/IoCWq07GaG4)
- [Rafael Souza](https://unsplash.com/photos/QxkBP3A9XmU)
- [Dillon McIntosh](https://unsplash.com/photos/SlGVAKyP20U)
- [Art Wave](https://unsplash.com/photos/algEQavPY4M)
- [Luke Chesser](https://unsplash.com/photos/pFqrYbhIAXs)
- [Alex](https://unsplash.com/photos/zMz14hsbpuU)
- [Gabe Rodriguez](https://unsplash.com/photos/eLUegVAjN7s)
- [Sylwia Bartyzel](https://unsplash.com/photos/FC9mIjVT-Yw)
- [Go Wild](https://unsplash.com/photos/V0yAek6BgGk)
- [Danka & Peter](https://unsplash.com/photos/tvicgTdh7Fg)
- [Alexander Shustov](https://unsplash.com/photos/2FrX56QL7P8)
- [Mouly Kumar](https://unsplash.com/photos/TuOiIpkIea8)
- [Rick Waalders](https://unsplash.com/photos/3HlgJNdnD7I)
- [Jean Kleisz](https://unsplash.com/photos/4yzPVohNuVI)
- [Yuriy Khimanin](https://unsplash.com/photos/o4H20aIIAt8)
- [Peter Besser](https://unsplash.com/photos/gq4kE8KRP8c)
- [Florian Klauer](https://unsplash.com/photos/t1mqA3V3-7g)
- [Rula Sibai](https://unsplash.com/photos/qVj3KuEikvg)
- [Alexander Shustov](https://unsplash.com/photos/OxzhYtL-00Y)
- [Linh Nguyen](https://unsplash.com/photos/YYegjUYIVeg)
- [Simon Pape](https://unsplash.com/photos/2kc8bigeqEI)
- [Dyaa Eldin](https://unsplash.com/photos/2fl-ocJ5MOA)
- [Christian Hebell](https://unsplash.com/photos/A6S-q3D67Ss)
- [Nick Turner](https://unsplash.com/photos/0EjvnhOkPLM)
- [Alejandro Escamilla](https://unsplash.com/photos/8yqds_91OLw)
- [Barcelona](https://unsplash.com/photos/o697BgRH_-M)
- [Tiago Gerken](https://unsplash.com/photos/vCqmY3bfqfo)
- [Sonja Langford](https://unsplash.com/photos/Y2PYfopoz-k)
- [Charlie Foster](https://unsplash.com/photos/xpkmxDGPz0Y)
- [Matteo Minelli](https://unsplash.com/photos/hlnucYOsL-c)
- [Sebastian Muller](https://unsplash.com/photos/VLdaxYyXJvw)
- [Kholodnitskiy Maksim](https://unsplash.com/photos/n6TWNDfyPwk)
- [Galymzhan Abdugalimov](https://unsplash.com/photos/ICW6QYOcdlg)
- [Good Free Photos](https://unsplash.com/photos/WO4bxwzHRe8)
- [Jennifer Trovato](https://unsplash.com/photos/baRYCsjO6z4)
- [Adam Przewoski](https://unsplash.com/photos/umchkHwkdyM)
- [Christopher Sardegna](https://unsplash.com/photos/4f7r1LuPYj8)
- [Paul Evans](https://unsplash.com/photos/CtkDsu4w-Rs)
- [Nicholas Swanson](https://unsplash.com/photos/agnhLQWqr1Q)
- [Aleks Dorohovich](https://unsplash.com/photos/zZvsEMPxjIA)
- [Zugr](https://unsplash.com/photos/kmF_Aq8gkp0)
- [Charlie Foster](https://unsplash.com/photos/yPaskTQiNjA)
- [Rodrigo Melo](https://unsplash.com/photos/eG3k60PrTGY)

</details>

The photos are demo content only and are not bundled with the app. The Magpie icon uses the Collector artwork in `assets/magpie-source.png`; its PNG, ICO, and ICNS exports are generated with `scripts/generate_icons.py` using Pillow. See `assets/README.md` for icon source and export instructions.
