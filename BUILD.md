# Сборка Sonora для Windows x64

Для сборки нужны PowerShell 7, Rust stable для MSVC с rustfmt и Clippy, Visual Studio Build Tools с C++ и Windows SDK, uv и CPython 3.12 x64 с библиотеками разработки. В проверенной конфигурации использованы Rust 1.101 и Python 3.12.14. Запускайте команды из корня проекта.

## Внешние компоненты

Подготовьте каталог `bin` рядом с Cargo.toml. Движки и веса не хранятся в Git.

| Файл в bin | Источник |
| --- | --- |
| whisper/whisper-cli.exe и библиотеки | [whisper.cpp b5907](https://github.com/ggml-org/whisper.cpp/releases/tag/b5907). Скопируйте whisper-cli.exe, whisper.dll, ggml*.dll из Release в bin/whisper. В варианте CUDA 12.4 добавьте cublas64_12.dll, cublasLt64_12.dll и cudart64_12.dll из того же архива. |
| ffmpeg.exe | [FFmpeg](https://ffmpeg.org/download.html), сборка с AAC, libopus и libmp3lame |
| node.exe | [Node.js](https://nodejs.org/en/download), версия 24 |
| ggml-tiny.bin, ggml-base.bin, ggml-small.bin | [Многоязычные модели Whisper](https://huggingface.co/ggerganov/whisper.cpp/tree/main) |
| translate-en_ru-1_9/model и translate-en_ru-1_9/sentencepiece.model | [Пакет Argos](https://argos-net.com/v1/translate-en_ru-1_9.argosmodel), извлеките указанные элементы как ZIP |

## Сборка и тестирование

```powershell
uv python install 3.12
./build.ps1 -Python (uv python find 3.12)
```

Сценарий собирает приложение в новом каталоге `dist/Sonora`, устанавливает зависимости в отдельное окружение поставки, проверяет форматирование, выполняет тесты и Clippy. В тесте экспорта FFmpeg генерирует односекундный ролик без сетевых запросов. Интернет нужен для установки зависимостей.

По умолчанию тесты после сборки проверяют готовый EXE на локальных данных. Для дополнительной проверки YouTube задайте перед сборкой переменную окружения `SONORA_TEST_LIST` со ссылкой на публичный плейлист с обложками и как минимум тремя доступными роликами. Тесты обращаются к YouTube напрямую и скачивают первую и третью записи во временный каталог с ограничением до 720p.

Запустите `dist/Sonora/Sonora.exe`. Сохраняйте структуру каталога при переносе. Для повторной сборки укажите другой путь через `-Destination`. Наличие файлов в каталоге разработки не даёт разрешения на их распространение. Перед выпуском проверьте лицензии конкретных сборок инструментов, зависимостей и моделей, уведомления и требования к исходным кодам.
