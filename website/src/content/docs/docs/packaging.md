---
title: Package your app
description: Make one file of an app that people can download and open.
---

`thinpane package` makes an [AppImage](https://appimage.org): one file with the app and all it
needs, which runs on most systems with Linux. There's nothing for Windows and macOS yet.

```sh
npm run package
```

This makes `target/package/My-app-0.1.0-x86_64.AppImage`.

:::note
It needs Podman or Docker, and a computer with an x86-64 processor. The app is built in a
container with Ubuntu 24.04, so that it also runs on systems older than yours. The first time
takes a while, as it downloads that and compiles React Native again.
:::

## What it's called

The version and the description come from `package.json`, and the rest from `app.json`:

```json title="app.json"
{
  "id": "com.example.my-app",
  "name": "My app",
  "icon": "assets/icon.png",
  "files": ["fonts"],
  "linux": {"categories": ["Utility"]}
}
```

| Field | What it's for |
| --- | --- |
| `id`, `name` | See [Set up your app](/docs/app/). |
| `icon` | A PNG or an SVG. It should be square, and a PNG at least 256 pixels wide. |
| `files` | Files and folders that the app needs, like [fonts](/docs/app/#fonts) or other programs. They have the same place next to the program as in the app's folder. Images that JavaScript imports are always there. |
| `linux.categories` | Where menus list the app, by [their names](https://specifications.freedesktop.org/menu-spec/latest/category-registry.html). |

## Licenses

Most of what an app is made of asks for its license to come with it. They're in `licenses.txt`, next
to the program, which an app can show:

```tsx
const licenses = await new File(Paths.bundle, 'licenses.txt').text();
```

It has those of npm packages, Rust packages, React Native, Hermes and everything else that's
compiled. What you add with `files` isn't in it. Packaging warns about packages that don't say what
their license is.

## Where it runs

On distributions from 2024 or later, like Ubuntu 24.04 and Debian 13, with Wayland.

People have to allow the file to run first, in its properties or with `chmod +x`. It doesn't add
itself to the menu of apps, so the dock may show another icon. Tools like
[Gear Lever](https://flathub.org/apps/it.mijorus.gearlever) add it. It doesn't update itself
either.
