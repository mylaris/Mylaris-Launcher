# Запуск Minecraft: Bedrock Edition

Mylaris Launcher включает отдельную вкладку **Minecraft: Bedrock Edition** в левой панели навигации для обнаружения и запуска официальных клиентов Bedrock на Windows.

## Что поддерживается

- **Minecraft: Bedrock Edition** (основной клиент, пакет `Microsoft.MinecraftUWP_8wekyb3d8bbwe`)
- **Minecraft Preview** (тестовая сборка, пакет `Microsoft.MinecraftWindowsBeta_8wekyb3d8bbwe`)
- Современные **GDK**-установки (например, `1.26.x`, с `Id="Game"` в `AppxManifest.xml`) и классические **UWP**-установки (`Id="App"`)
- Определение текущей версии и статуса запуска (`Запущено`, `Установлено`, `Не установлено`)
- Быстрое открытие папки данных игры:
  - GDK: `%APPDATA%\Minecraft Bedrock` (или `Minecraft Bedrock Preview`)
  - UWP: `%LOCALAPPDATA%\Packages\<PackageFamilyName>\LocalState\games\com.mojang`
- Переход на страницу Microsoft Store, если клиент еще не установлен

## Как запустить

1. Откройте вкладку **Minecraft: Bedrock Edition** в левой панели навигации (иконка куба рядом с разделом обзора).
2. Если клиент установлен через Microsoft Store или Xbox App, нажмите **Играть**.
3. Запуск выполняется штатно через Windows `shell:AppsFolder\<PackageFamilyName>!<AppId>`.
4. Чтобы открыть папку с мирами, ресурспаками и настройками, нажмите **Папка данных**.
5. Если нужная версия не найдена, нажмите **Открыть в Microsoft Store**, установите игру и нажмите **Обновить**.

## Ограничения

- Запуск Bedrock Edition поддерживается только на Windows 10/11.
- Авторизация и проверка лицензии выполняются средствами вашего аккаунта Microsoft / Xbox внутри самой игры.
- Управление несколькими версиями Bedrock и скачивание сторонних `.appx` / `.msixvc` пакетов не входят в данную функцию.
