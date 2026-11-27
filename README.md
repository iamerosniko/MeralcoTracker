# Meralco Tracker

A daily meter log for the browser and Android. You set the Meralco cutoff day and the last bill’s reading, then save the meter whenever you look at it. Each save keeps the timestamp, the kWh since the previous reading, and how many people were home. Wrong numbers can be corrected. The log lives in a SQLite file.

The browser and the phone do not share one database. `dx serve` writes `meralco.db` in this folder. The Android app writes its own file in the app’s private storage.

## Browser

```bash
dx serve --web
```

Open the URL the dev server prints. Readings survive a refresh in `meralco.db`.

## Android

Install the Android SDK and NDK, start an emulator or plug in a device, then:

```bash
dx serve --android
```
