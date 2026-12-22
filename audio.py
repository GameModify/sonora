from pathlib import Path
import re, sys, subprocess

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT / 'lib'))
import imageio_ffmpeg
from yt_dlp import YoutubeDL

def download(value):
    match = re.fullmatch(r'(?:(?:https?://)?(?:(?:www|m)\.)?twitch\.tv/videos/)?([0-9]+)/?(?:[?#].*)?', value.strip(), re.I)
    if not match:
        raise ValueError('Нужна ссылка вида https://www.twitch.tv/videos/123456 или номер записи.')
    vid = match[1]
    folder = ROOT / 'Audio'
    folder.mkdir(exist_ok=True)
    target = folder / f'Twitch_{vid}.m4a'
    if target.exists():
        print('Файл уже существует:', target)
        return
    temp = target.with_suffix('.tmp.m4a')
    raw = target.with_suffix('.ts')
    ffmpeg = imageio_ffmpeg.get_ffmpeg_exe()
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
    print('Сохраняю звук в M4A...')
    subprocess.run([ffmpeg,'-nostdin','-loglevel','error','-y','-i',str(raw),
                    '-map','0:a:0','-c:a','copy',str(temp)], check=True)
    temp.rename(target)
    raw.unlink()
    print('Готово:', target)

if __name__ == '__main__':
    try:
        download(sys.argv[1] if len(sys.argv)>1 else input('Вставьте ссылку на запись Twitch и нажмите Enter: '))
    except KeyboardInterrupt:
        sys.exit('Остановлено. Для продолжения снова введите ссылку.')
    except Exception as exc:
        if 'Requested format' in str(exc):
            sys.exit('Twitch не предоставил отдельную аудиодорожку. Видео не скачивалось.')
        sys.exit('Ошибка: '+str(exc))
