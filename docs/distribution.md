# Збірка та поширення

Інсталятори й дані користувача. Читай, коли задача про збірку, CI, встановлення, автооновлення чи реліз.

## Збірка

- Локально: `npm run tauri build` — під поточну ОС.
- Windows: GitHub Actions, `.github/workflows/build-windows.yml`, запуск лише вручну (`workflow_dispatch`); runner `windows-latest`, Node 26. Артефакт `kpi-hub-windows` (NSIS `.exe` і `.msi`), зберігається 14 днів. Збирається те, що запушено на GitHub, а не локальні коміти.
- `src-tauri/tauri.conf.json`: `bundle.targets` = `nsis`, `msi`, `app`, `dmg`; NSIS `installMode: currentUser`, мова установника — українська (без вибору мови), WiX `uk-UA`; WebView2 — `downloadBootstrapper` (за відсутності WebView2 потрібен інтернет під час встановлення). Мінімальна macOS - 11.0 (`bundle.macOS.minimumSystemVersion`).
- Назва «КПІ Хаб», версія `1.0.0`.
- `LICENSE` і `THIRD_PARTY_NOTICES` кладуться в інсталятори через `bundle.resources` (macOS: `Contents/Resources`, Windows: поряд із `.exe`).

## Реліз

`.github/workflows/release.yml`: тег `v*` (наприклад `v1.0.0`) або ручний запуск збирає `.dmg` (Apple Silicon) і `.exe` + `.msi` (Windows x64) та створює чернетку звичайного (не prerelease) Release; файли треба перевірити й опублікувати вручну. Перед релізом версія задається в трьох файлах (`src-tauri/tauri.conf.json`, `package.json`, `src-tauri/Cargo.toml`), а тег називається `v` + версія (`v1.0.0`). Версія має бути числовою: суфікс на кшталт `-beta.1` у ній ламає збірку `.msi`.

Підпис macOS у релізі - ad-hoc (`APPLE_SIGNING_IDENTITY: "-"`, без сертифіката й секретів). Він не замінює підпис Apple Developer і нотаризацію: при першому запуску macOS усе одно попередить, як це обійти - описано в README.

## Встановлення непідписаних збірок

Збірки не підписані сертифікатом розробника (у `release.yml` для macOS є лише ad-hoc підпис; `build-windows.yml` і локальна збірка не підписують нічого).
- macOS: правий клік → «Відкрити», або `xattr -cr <шлях до .app>`. **Перевірити:** у macOS 15 і новіших обхід через правий клік прибрано — тоді «Системні параметри» → «Приватність і безпека» → «Усе одно відкрити».
- Windows SmartScreen: «Докладніше» → «Все одно запустити» (перевірити точні написи на Windows).

## Дані користувача

- Windows: `%APPDATA%\ua.kpihub.app`; macOS: `~/Library/Application Support/ua.kpihub.app` (app data dir Tauri; вміст — `docs/materials.md`).
- **`identifier` = `ua.kpihub.app` не змінювати:** від нього залежить папка даних.
- Закриття вікна ховає застосунок у трей / menu bar; вихід — через меню іконки.

## План автооновлення (ще не реалізовано)

`tauri-plugin-updater`, власний ключ підпису оновлень (приватний ключ — поза репозиторієм), `latest.json` на GitHub Releases, екран «Що нового».
