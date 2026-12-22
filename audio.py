from pathlib import Path
import re, sys, subprocess

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT / 'lib'))
import imageio_ffmpeg
from yt_dlp import YoutubeDL

FORMATS = {
    'm4a': ('исходный звук, без перекодирования', ['copy']),
    'mp3': ('192 кбит/с', ['libmp3lame', '-b:a', '192k']),
    'opus': ('128 кбит/с, компактный файл', ['libopus', '-b:a', '128k']),
    'wav': ('PCM 16 бит, большой файл', ['pcm_s16le', '-rf64', 'auto']),
    'flac': ('сжатие без дополнительных потерь', ['flac']),
}


def choose_format():
    print('Выберите формат звука')
    choices = {}
    for number, (ext, (description, _)) in enumerate(FORMATS.items(), 1):
        choices[str(number)] = ext
        print(f'  {number}. {ext.upper()} - {description}')
    while True:
        answer = input('Номер или название формата [Enter = M4A]: ').strip().lower() or '1'
        ext = choices.get(answer, answer)
        if ext in FORMATS:
            return ext
        print('Введите число от 1 до 5 или название из списка.')


def save_audio(source, target):
    ext = target.suffix[1:]
    temp = target.with_suffix('.tmp.' + ext)
    print(f'Сохраняю звук в {ext.upper()}...', flush=True)
    subprocess.run([imageio_ffmpeg.get_ffmpeg_exe(), '-nostdin', '-loglevel', 'error',
                    '-stats', '-y', '-i', str(source), '-map', '0:a:0', '-c:a',
                    *FORMATS[ext][1], str(temp)], check=True)
    temp.rename(target)
    print('Готово:', target)


def download(value, ext='m4a'):
    if ext not in FORMATS:
        raise ValueError('Допустимые форматы - ' + ', '.join(FORMATS))
    match = re.fullmatch(r'(?:(?:https?://)?(?:(?:www|m)\.)?twitch\.tv/videos/)?([0-9]+)/?(?:[?#].*)?', value.strip(), re.I)
    if not match:
        raise ValueError('Нужна ссылка вида https://www.twitch.tv/videos/123456 или номер записи.')
    vid = match[1]
    folder = ROOT / 'Audio'
    folder.mkdir(exist_ok=True)
    target = folder / f'Twitch_{vid}.{ext}'
    if target.exists():
        print('Файл уже существует:', target)
        return
    original = target.with_suffix('.m4a')
    if original.exists():
        print('Использую сохранённый M4A без повторной загрузки.')
        return save_audio(original, target)
    raw = target.with_suffix('.ts')
    opts = dict(format='bestaudio', outtmpl=str(raw), concurrent_fragment_downloads=8,
                hls_prefer_native=True, hls_use_mpegts=True, fixup='never',
                skip_unavailable_fragments=False, fragment_retries=8,
                socket_timeout=20, noplaylist=True, no_warnings=True)
    with YoutubeDL(opts) as ydl:
        info = ydl.extract_info('https://www.twitch.tv/videos/'+vid, download=False)
        if info.get('is_live'):
            raise ValueError('Дождитесь окончания трансляции.')
        print(info.get('title'), ' / ', info.get('duration_string'), ' / ', info.get('format_id'))
        if info.get('vcodec') != 'none':
            raise ValueError('Нет отдельной дорожки аудио.')
        if not raw.exists():
            ydl.process_info(info)
    save_audio(raw, target)
    raw.unlink()

if __name__ == '__main__':
    try:
        if len(sys.argv) > 1:
            download(sys.argv[1], sys.argv[2].lower() if len(sys.argv) > 2 else 'm4a')
        else:
            link = input('Вставьте ссылку на запись Twitch и нажмите Enter: ')
            download(link, choose_format())
    except KeyboardInterrupt:
        sys.exit('Остановлено. Для продолжения снова введите ссылку.')
    except Exception as exc:
        if 'Requested format' in str(exc):
            sys.exit('Twitch не предоставил отдельную аудиодорожку. Видео не скачивалось.')
        sys.exit('Ошибка: '+str(exc))
