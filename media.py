from pathlib import Path
import os, sys, re, subprocess, tempfile, time
from urllib.parse import urlsplit
from yt_dlp import YoutubeDL
from yt_dlp.downloader.external import FFmpegFD
from yt_dlp.utils import sanitize_filename

BIN = Path(__file__).resolve().parent / 'bin'
AUDIO = ['M4A','MP3','Opus','WAV','FLAC']
VIDEO = ['MP4','MKV']
LANG = {'Авто':'auto','Русский':'ru','Английский':'en','Украинский':'uk'}

def no_external(*args, **kwargs):
    raise RuntimeError('Этот поток требует внешнего загрузчика. Выберите другое качество.')
FFmpegFD.real_download = no_external

def inspect_url(url, proxy):
    u = urlsplit(url)
    domain = (u.hostname or '').lower()
    if u.scheme not in ('http','https') or not any(domain == d or domain.endswith('.'+d) for d in ('youtu.be','youtube.com','twitch.tv')):
        raise ValueError('Вставьте ссылку на видео YouTube или запись Twitch.')
    if domain.endswith('twitch.tv') and not re.fullmatch('/videos/[0-9]+/?',u.path):
        raise ValueError('Нужна запись Twitch вида twitch.tv/videos/123456.')
    with engine(proxy) as y:
        i = y.extract_info(url, download=False)
    if i.get('is_live') or i.get('entries') is not None or not i.get('formats'):
        raise ValueError('Выберите отдельное видео или завершённую запись.')
    with engine(proxy) as y:
        # Reuse the same proxy policy as the media requests. A missing image is harmless.
        thumbs=[t for t in i.get('thumbnails',[]) if t.get('url') and t.get('width',0) and 320<=t['width']<=960]
        urls=[t['url'] for t in reversed(thumbs)]+[i.get('thumbnail')]
        for src in list(dict.fromkeys(urls))[:3]:
            if not src or not src.startswith('https://'):continue
            try:
                from yt_dlp.networking import Request
                with y.urlopen(Request(src, extensions={'timeout':4})) as response:
                    data=response.read(4*1024*1024+1)
                if 1000<len(data)<=4*1024*1024:
                    i['_poster']=data
                    break
            except Exception:
                continue
        return i

def engine(proxy, hook=None):
    if proxy and (urlsplit(proxy).scheme not in ['http','https','socks5','socks5h'] or not urlsplit(proxy).hostname or not urlsplit(proxy).port):
        raise ValueError('Укажите прокси с протоколом, адресом и портом.')
    return YoutubeDL(dict(proxy=proxy, quiet=True, noprogress=True, no_warnings=True, cachedir=False,
        js_runtimes={'node':{'path':str(BIN/'node.exe')}}, remote_components=set(),
        noplaylist=True, playlistend=1, socket_timeout=18, retries=4, fragment_retries=5,
        concurrent_fragment_downloads=8, hls_prefer_native=True, skip_unavailable_fragments=False,
        progress_hooks=[hook] if hook else [], fixup='never', color='no_color', format='bv*+ba/b'))

def choices(info, video, ext):
    formats=[f for f in reversed(info['formats']) if f.get('protocol') in ('https','http','m3u8','m3u8_native','http_dash_segments') and not f.get('has_drm')]
    aud=[f for f in formats if f.get('vcodec')=='none' and f.get('acodec')!='none']
    if ext in ('MP4','M4A'):
        aud.sort(key=lambda f:not str(f.get('acodec')).startswith('mp4a'))
    if not video:
        for a in aud:
            rate=round(a.get('abr') or a.get('tbr') or 0)
            yield '  ·  '.join(filter(None,[str(a.get('acodec') or 'Аудио').split('.')[0].replace('mp4a','AAC'), f'{rate} кбит/с' if rate else '',a.get('language'),a.get('format_note') if 'DRC' in str(a.get('format_note')) else ''])),[a]
        return
    seen=set()
    for f in sorted(formats,key=lambda f:(f.get('height') or 0,f.get('fps') or 0, str(f.get('vcodec')).startswith('avc')),reverse=True):
        if not f.get('height') or f.get('vcodec')=='none': continue
        tracks=[f]
        if f.get('acodec')=='none':
            if not aud: continue
            tracks.append(aud[0])
        key=f"{f['height']}p  ·  {round(f.get('fps') or 0) or '-'} fps  ·  {str(f.get('vcodec')).split('.')[0].replace('avc1','H.264').replace('av01','AV1').replace('vp09','VP9').replace('vp9','VP9')}"
        if key not in seen:
            seen.add(key)
            yield key,tracks

def size(n):
    return f'{n/2**30:.2f} ГБ' if n>=2**30 else f'{n/2**20:.1f} МБ'

def transcode(inputs, out, codec, stop):
    cmd=[str(BIN/'ffmpeg.exe'),'-nostdin','-v','error','-y']
    for p in inputs: cmd+=['-protocol_whitelist','file,pipe','-i',str(p)]
    ext=out.suffix[1:].upper()
    if ext in VIDEO:
        cmd+=['-map','0:v:0','-map',f'{len(inputs)-1}:a:0','-c:v','copy']
    else: cmd+=['-map','0:a:0']
    aac=['copy'] if str(codec).startswith(('mp4a','aac')) else ['aac','-b:a','192k']
    args={'MP4':aac,'MKV':['copy'],'M4A':aac,'MP3':['libmp3lame','-b:a','192k'],
          'OPUS':['libopus','-b:a','128k'],'FLAC':['flac'],'WAV':['pcm_s16le','-rf64','auto'],
          'PCM':['pcm_s16le','-ac','1','-ar','16000','-f','s16le']}
    with tempfile.TemporaryFile() as err:
        with subprocess.Popen(cmd+['-c:a',*args[ext],str(out)],stderr=err,stdout=subprocess.DEVNULL,creationflags=subprocess.CREATE_NO_WINDOW) as p:
            while p.poll() is None:
                if stop.wait(.15):
                    p.kill()
                    raise InterruptedError()
            if p.returncode:
                err.seek(0)
                raise ValueError('FFmpeg - '+err.read().decode(errors='replace')[-350:])

MODELS={'Tiny':'Быстрая проверка · 78 МБ','Base':'Баланс скорости и точности · 148 МБ','Small':'Больше деталей, медленнее · 488 МБ'}

def russian(text,report,stop):
    from ctranslate2 import Translator
    from sentencepiece import SentencePieceProcessor
    folder=BIN/'translate-en_ru-1_9'
    tok=SentencePieceProcessor(model_file=str(folder/'sentencepiece.model'))
    translator=Translator(str(folder/'model'),device='cpu',compute_type='int8',intra_threads=min(4,os.cpu_count() or 2))
    sentences=re.split(r'(?<=[.!?])\s+', ' '.join(text.split()))
    chunks=[]
    for sentence in sentences:
        tokens=tok.encode(sentence,out_type=str)
        chunks.extend(tokens[i:i+180] for i in range(0,len(tokens),180))
    result=[]
    for i in range(0,len(chunks),6):
        if stop.is_set():raise InterruptedError()
        report('Перевод на русский',int(100*i/len(chunks)))
        batch=translator.translate_batch(chunks[i:i+6],beam_size=3,max_decoding_length=320)
        result.extend(tok.decode(item.hypotheses[0]).strip() for item in batch)
    if not any(result):raise ValueError('Модель вернула пустой перевод.')
    return '\n'.join(result)+'\n'

def transcript(src, tmp, lang, report, stop, model_name='Base'):
    if model_name not in MODELS:raise ValueError('Неизвестная модель Whisper.')
    import numpy as np
    from pywhispercpp.model import Model
    pcm=tmp/'voice.pcm'
    transcode([src],pcm,None,stop)
    model=Model(str(BIN/f'ggml-{model_name.lower()}.bin'),n_threads=min(6,os.cpu_count() or 2),print_progress=False,print_realtime=False,translate=False,language=lang)
    lines=[]
    with pcm.open('rb') as f:
        while buf:=f.read(32000*300):
            if stop.is_set(): raise InterruptedError()
            segments=model.transcribe(np.frombuffer(buf,dtype='<i2').astype('float32')/32768,abort_callback=stop.is_set)
            lines.extend(s.text.strip() for s in segments if s.text.strip())
            report('Whisper '+model_name,int(f.tell()*100/pcm.stat().st_size))
    if stop.is_set(): raise InterruptedError()
    if not lines: raise ValueError('Не удалось распознать речь.')
    return '\n'.join(lines)+'\n'

def export(folder,info,tracks,local,ext,extra,txt,lang,proxy,report,stop,model_name='Base',translate_ru=False):
    folder.mkdir(exist_ok=True,parents=True)
    name=local.stem if local else sanitize_filename(info['title'],restricted=False)+' ['+info['id']+']'
    name=re.sub(r'[<>:"/\\|?*\x00-\x1f]','_',name)[:105].strip(' .') or 'Media'
    done=[]
    def publish(path,tag=""):
        dest=folder/(name+tag+path.suffix)
        n=1
        while dest.exists():
            n+=1
            dest=folder/f'{name} ({n}){tag}{path.suffix}'
        if stop.is_set(): raise InterruptedError()
        path.rename(dest)
        done.append(dest)
    with tempfile.TemporaryDirectory(dir=folder) as temp:
        tmp=Path(temp)
        sources=[local] if local else []
        codec=None
        if not local:
            if not tracks: raise ValueError('Подходящего потока нет.')
            codec=tracks[-1].get('acodec')
            for index,track in enumerate(tracks,1):
                last=[0.]
                def hook(d):
                    if stop.is_set(): raise InterruptedError()
                    if time.monotonic()-last[0]<.2: return
                    last[0]=time.monotonic()
                    total=d.get('total_bytes') or d.get('total_bytes_estimate')
                    got=d.get('downloaded_bytes',0)
                    report(f'Загрузка {index}/{len(tracks)}   ·   {size(got)}   ·   {size(d.get("speed") or 0)}/с',min(99,int(100*got/total)) if total else -1)
                src=tmp/f'track{index}.{track["ext"]}'
                report(f'Подключение  {index}/{len(tracks)}',-1)
                with engine(proxy,hook) as y:
                    data={k:info[k] for k in ('id','title','extractor','extractor_key','http_headers','webpage_url','duration') if k in info}
                    data.update(track)
                    result=y.dl(str(src),data)
                    if stop.is_set(): raise InterruptedError()
                    if not result[0] or not src.exists(): raise ValueError('Не удалось загрузить поток.')
                sources.append(src)
        for fmt in (ext,extra):
            if not fmt or fmt=='TXT': continue
            report('Сохранение '+fmt,-1)
            out=tmp/('export.'+fmt.lower())
            transcode(sources if fmt in VIDEO else sources[-1:],out,codec,stop)
            publish(out)
        if txt or ext=='TXT':
            report('Подготовка звука для Whisper',-1)
            out=tmp/'speech.txt'
            try:
                text=transcript(sources[-1],tmp,lang,report,stop,model_name)
                out.write_text(text,encoding='utf-8-sig')
                publish(out)
            except Exception as e:
                if done and not stop.is_set(): raise ValueError('Медиа сохранено. Ошибка TXT - '+str(e))
                raise
            if translate_ru and lang=='en':
                try:
                    report('Подготовка перевода',-1)
                    out.write_text(russian(text,report,stop),encoding='utf-8-sig')
                    publish(out,'.ru')
                except Exception as e:
                    if stop.is_set():raise
                    raise ValueError('Исходный TXT сохранён. Не удалось перевести - '+str(e))
    return done
