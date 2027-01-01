# Система тем и кастомизация Mylaris Launcher

Mylaris Launcher поддерживает встроенные цветовые схемы, быструю настройку акцента и радиуса скругления, а также пользовательские CSS-темы в формате Vencord / BetterDiscord (`.theme.css`).

---

## 1. Встроенные темы

Откройте **Settings -> Appearance** (Настройки -> Внешний вид), чтобы переключить тему:

- **Pastel Purple** — фирменная пастельно-фиолетовая тема Mylaris Launcher (используется по умолчанию).
- **Catppuccin Mocha** — мягкая тёмная палитра с лавандовым акцентом.
- **Dracula** — классическая тёмная схема с контрастным фиолетовым акцентом.
- **Nord** — холодная скандинавская палитра в серо-голубых тонах.
- **Rosé Pine** — спокойная тёмная схема с приглушённым аметистовым и розовым оттенками.
- **Dark / Light / OLED / Retro** — стандартные темы Modrinth App.
- **Sync with system** — автоматическое переключение между светлой и выбранной тёмной темой вслед за ОС.

---

## 2. Настройка акцента и скругления углов

В разделе **Accent & Interface Customization**:

1. Выберите один из готовых цветовых пресетов акцента (Pastel Lavender, Royal Amethyst, Sakura Pink, Sky Cyan, Emerald, Amber Gold) или нажмите **Custom**, чтобы указать любой цвет через палитру.
2. Нажмите **Reset**, чтобы вернуться к стандартному акценту текущей темы.
3. Выберите степень скругления интерфейса: **Sharp**, **Default**, **Rounded** или **Extra Rounded**.

---

## 3. Пользовательские темы (формат Vencord `.theme.css`)

Вы можете подключать любые `.css` и `.theme.css` файлы с метаданными в стиле Vencord / BetterDiscord.

### Где хранятся темы

Темы сохраняются в подпапке `themes` внутри каталога настроек лаунчера.
Чтобы открыть её напрямую, перейдите в **Settings -> Appearance -> Custom Themes -> Open Themes Folder**.

### Структура файла темы

В начале `.theme.css` файла можно указать блок метаданных JSDoc с тегами `@name`, `@author`, `@version`, `@description`, `@website` и `@source`:

```css
/**
 * @name Lavender Dusk
 * @author Mylaris Team
 * @version 1.0.0
 * @description Мягкая фиолетовая тема с полупрозрачными карточками
 * @website https://example.com
 * @source https://example.com/lavender-dusk.theme.css
 */

:root,
html.dark-mode,
html.pastel-purple-mode {
  /* Основной акцент */
  --color-brand: #b98eff;
  --color-brand-highlight: rgba(185, 142, 255, 0.22);
  --color-brand-shadow: rgba(168, 85, 247, 0.52);
  --color-accent-contrast: #140e22;

  /* Поверхности (от фона к карточкам и кнопкам) */
  --surface-1: #120f1a;
  --surface-1-5: #161220;
  --surface-2: #1a1626;
  --surface-2-5: #201b2f;
  --surface-3: #251f36;
  --surface-4: #302846;
  --surface-5: #3f355c;

  /* Текст */
  --color-text-primary: #f5f0ff;
  --color-text-default: #d6c8ee;
  --color-text-tertiary: #9e8ec0;

  /* Градиенты боковой панели и прогресс-баров */
  --brand-gradient-bg: linear-gradient(
    0deg,
    rgba(52, 34, 88, 0.34) 0%,
    rgba(148, 98, 232, 0.14) 100%
  );
  --brand-gradient-border: rgba(196, 155, 255, 0.16);
  --loading-bar-gradient: linear-gradient(to right, #a855f7 0%, #d8b4fe 100%);

  /* Радиусы скругления */
  --radius-sm: 0.6rem;
  --radius-md: 0.85rem;
  --radius-lg: 1.1rem;
  --radius-xl: 1.4rem;
}
```

### Основные CSS-переменные лаунчера

| Переменная | Назначение |
| --- | --- |
| `--surface-1` .. `--surface-5` | Уровни фона: от основного холста (`--surface-1`) до приподнятых карточек (`--surface-3`), кнопок (`--surface-4`) и границ (`--surface-5`). |
| `--color-brand` | Главный акцентный цвет кнопок, активных вкладок и иконок. |
| `--color-brand-highlight` | Полупрозрачная подсветка активных элементов. |
| `--color-brand-shadow` | Тень акцентных элементов. |
| `--color-accent-contrast` | Цвет текста поверх `--color-brand`. |
| `--color-text-primary` / `--color-contrast` | Заголовки и основной яркий текст. |
| `--color-text-default` / `--color-base` | Обычный текст интерфейса. |
| `--color-text-tertiary` / `--color-secondary` | Второстепенный текст и подписи. |
| `--color-button-bg` | Фон стандартных кнопок. |
| `--color-button-border` | Цвет рамки кнопок. |
| `--color-divider` | Цвет разделительных линий. |
| `--brand-gradient-bg` | Фон правой боковой панели. |
| `--brand-gradient-border` | Граница и разделители боковой панели. |
| `--loading-bar-gradient` | Градиент полосы загрузки. |
| `--radius-xs` .. `--radius-xl` | Радиусы скругления элементов интерфейса. |

---

## 4. Способы подключения тем

1. **Installed (Локальные файлы)**:
   - Нажмите **Create Theme**, чтобы создать шаблон и сразу отредактировать его во встроенном редакторе CSS.
   - Нажмите **Import .css File**, чтобы загрузить готовый `.css` / `.theme.css` файл с диска.
   - Либо положите файлы в папку `themes` и нажмите **Reload Themes**.
   - Переключайте темы тумблером; можно включать несколько CSS-файлов одновременно.

2. **Online Themes (Ссылки HTTPS)**:
   - Вставьте прямые `https://` ссылки на CSS-файлы (например, `raw.githubusercontent.com/.../*.theme.css`) по одной в строке и нажмите **Apply & Reload URLs**.
   - Подключайте удалённые стили только из источников, которым доверяете.

3. **Quick CSS**:
   - Вкладка для мгновенных правок: любой написанный CSS применяется к интерфейсу сразу без перезапуска лаунчера и сохраняется автоматически.

---

## 5. Студия тем и пользовательские обои (v1.8.0)

Во вкладке **Studio & Wallpapers** (**Студия и обои**) внутри **Settings -> Appearance -> Custom Themes** доступны визуальный редактор тем и менеджер фонов.

### Визуальный редактор с живым предпросмотром

- Переключение готовых палитр: **Pastel Purple**, **Midnight Neon**, **Sakura Glass**, **Emerald Forest**, **Nord Frost**, **AMOLED Violet**.
- Отдельные цветовые пикеры для акцента, фона, карточек, контролов, основного и контрастного текста.
- Ползунки **непрозрачности поверхностей** (`45%`–`100%`) и **радиуса скругления** (`0.25x`–`1.75x`).
- Мини-превью интерфейса обновляется мгновенно при изменении любого параметра.
- Кнопка **Export .theme.css** сохраняет готовую Vencord-совместимую тему в папку `themes` и включает её автоматически. Параметры активных обоев сохраняются в комментарии `/* @mylaris-wallpaper ... */`.

### Пользовательские обои и градиенты

- Поддерживаемые режимы: **None** (без обоев), **Gradient** (готовые пресеты и произвольный CSS-градиент), **Media File**.
- Поддерживаемые форматы медиафайлов: `PNG`, `JPG`, `JPEG`, `WebP`, `GIF`, `WebM`, `MP4` (до **50 MB** на файл).
- Импортированные файлы копируются в `<settings_dir>/themes/wallpapers/` (обычно `%APPDATA%\MylarisLauncher\themes\wallpapers\`) и отдаются через защищённый протокол `asset://`.
- Доступны ползунки **Blur** (`0–24 px`), **Dimming overlay** (`0–85%`), **Panel glass opacity** (`55–98%`) и **Saturation** (`50–160%`).
