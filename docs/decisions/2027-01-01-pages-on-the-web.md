# What needs a browser opens as a code for a phone, or in the console's browser

(2027-01-01, #29) The owner wanted no separate test app and no secret file: one switch in Settings > Developer, for everything an extension
leaves to a browser.

- One screen for all of it: a QR code with the site's real address, and a button for the console's browser. From the Album only the code.
- A source, or an error about a login, opens through the relay, so that the login counts. A manga or a chapter opens directly: there is
  nothing to bring back, and a video or a strict check works better without the app in between.
- If a check stops the relay, the screen says so, and the same button then opens the page directly.
- What is done on the phone stays there. Logging in for the app from a phone would send the password readable through the Wi-Fi.
- The extension says where a manga or a chapter is. If it can't, the site's first page opens.
- The code is made by the library `qrcodegen` (MIT), in the core.
- The diagnostics moved from the hidden place behind the version to the same page.
- A console may refuse its browser: "This feature is not available." One with firmware 23.6.0 did, and refused its second browser, the one
  for the login page of a Wi-Fi, as well. Others report this since firmware 21, where Nintendo's servers are blocked or the console is banned.
  The app can't change that, so there the code for the phone is what remains.
