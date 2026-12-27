import os, sys, threading, tempfile
from pathlib import Path
if sys.stdout is None: sys.stdout=open(os.devnull,'w')
if sys.stderr is None: sys.stderr=open(os.devnull,'w')
from PySide6.QtWidgets import (QApplication,QWidget,QLabel,QLineEdit,QComboBox,QCheckBox,QPushButton,QProgressBar,QHBoxLayout,QVBoxLayout,QFileDialog,QMessageBox,QDialog,QDialogButtonBox,QFrame,QButtonGroup)
from PySide6.QtGui import QIcon,QDesktopServices,QPainter,QPixmap,QColor,QPen
from PySide6.QtCore import Qt,QThread,Signal,QSettings,QStandardPaths,QUrl,QTimer
import media as m

from PySide6.QtWidgets import QListWidget,QListWidgetItem,QGraphicsOpacityEffect,QSizePolicy,QStyle
from PySide6.QtCore import QVariantAnimation,QPoint,QRectF,QSize,QPropertyAnimation,QEasingCurve,QParallelAnimationGroup,QEvent
from PySide6.QtGui import QPainterPath,QImageReader
from PySide6.QtSvg import QSvgRenderer
from urllib.parse import urlsplit,quote,unquote

STYLE="""
QWidget {font: 10.5pt 'Segoe UI'; color:#1b2b38;}
QWidget#main,QDialog {background:#f4f6f8;}
QFrame#sheet {background:white;border:1px solid #dfe5e9;border-radius:16px}
QLabel#brand {font:700 18pt 'Segoe UI';letter-spacing:-0.8px}
QLabel#sub {color:#586d7b;font-size:10pt;}
QLabel#title {font:600 12pt 'Segoe UI';}
QLabel#head {font:600 10pt 'Segoe UI';color:#394e5a}
QLineEdit,QPushButton {background:white;border:1px solid #d3dde2;border-radius:9px;padding:0 13px;min-height:38px;}
QLineEdit:focus {border:1px solid #0b8976;}
QPushButton {font-weight:600;}
QPushButton:hover {background:#eff6f5;border-color:#94bfb5;}
QPushButton:pressed {background:#d7eee8;}
QPushButton:focus {border-color:#128979}
QFrame#switch {background:#eef2f5;border-radius:11px;}
QPushButton#mode {background:transparent;color:#536572;border:1px solid transparent;min-height:34px;border-radius:8px;}
QPushButton#mode:hover {background:#e2e9ed;}
QPushButton#mode:checked {background:#fff;color:#05695e;border-color:#d6e1e3;}
QPushButton#primary {background:#087567;color:white;border:1px solid #087567;padding:0 24px;min-height:42px;}
QPushButton#primary:hover {background:#066056;}
QPushButton#primary:pressed {background:#024b43;}
QPushButton#file,QPushButton#help {border-color:transparent;background:transparent;color:#076e63;padding:0 6px;}
QPushButton#file:hover,QPushButton#help:hover {background:#e8f4f1;}
QPushButton#help {min-height:26px;font-size:10pt;}
QPushButton:disabled,QPushButton#primary:disabled,QPushButton#mode:disabled {background:#e9eef1;color:#748690;border-color:#e0e7eb;}
QProgressBar {background:#dce4e8;border:0;border-radius:3px;}
QProgressBar::chunk {background:#0b8d78;border-radius:3px;}
QListWidget {background:white;border:1px solid #c5d3d9;border-radius:10px;padding:4px;outline:none;}
QListWidget::item {border-radius:6px;padding-left:9px;color:#213541;}
QListWidget::item:hover {background:#f0f4f6;}
QListWidget::item:selected {background:#e1f4ef;color:#006756;}
QScrollBar:vertical {background:transparent;width:8px}
QScrollBar::handle:vertical {background:#b4c6cf;border-radius:4px;min-height:24px}
QScrollBar::add-line:vertical,QScrollBar::sub-line:vertical {height:0}
"""
paths={
'net':'M2 12h20 M12 2C-1 2 -1 22 12 22S25 2 12 2 M12 2Q3 12 12 22Q21 12 12 2',
'folder':'M2 6Q2 4 4 4H9L12 7H20Q22 7 22 9V18Q22 20 20 20H4Q2 20 2 18Z M2 10H22',
'video':'M3 5H21V19H3Z M10 9L15 12L10 15Z',
'sound':'M3 10V14 M7 6V18 M12 3V21 M17 7V17 M21 10V14',
'text':'M4 5H20 M4 10H20 M4 15H20 M4 20H14',
'down':'M12 3V16 M6 10L12 16L18 10 M4 16V21H20V16',
'play':'M8 5L19 12L8 19Z',
'check':'M5 12L10 17L20 6'}
def symbol(k,color='#42606b'):
    pix=QPixmap(48,48);pix.fill(Qt.transparent)
    svg=QSvgRenderer(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{paths[k]}" fill="none" stroke="{color}" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"/></svg>'.encode())
    p=QPainter(pix);svg.render(p);p.end()
    return QIcon(pix)

class Toggle(QCheckBox):
    def __init__(self,text):
        super().__init__(text);self.setCursor(Qt.PointingHandCursor)
        self.setMinimumHeight(30);self.setSizePolicy(QSizePolicy.Expanding,QSizePolicy.Fixed)
        self.slide=QVariantAnimation(self)
        self.slide.setDuration(150);self.slide.setEasingCurve(QEasingCurve.OutCubic)
        self.slide.valueChanged.connect(self.update_position);self.x=0.
        self.toggled.connect(self.animate)
    def animate(self,state):
        self.slide.stop();self.slide.setStartValue(self.x);self.slide.setEndValue(float(state));self.slide.start()
    def update_position(self,x):
        self.x=x;self.update()
    def hitButton(self,p):return self.rect().contains(p)
    def paintEvent(self,e):
        p=QPainter(self);p.setRenderHint(QPainter.Antialiasing)
        y=self.height()//2
        p.setPen(Qt.NoPen);p.setBrush(QColor('#087567' if self.isChecked() else '#a0b0bb'));p.drawRoundedRect(0,y-10,36,20,10,10)
        p.setBrush(Qt.white);p.drawEllipse(QRectF(3+16*self.x,y-7,14,14))
        p.setPen(QColor('#087567' if self.hasFocus() else '#233a47'));p.drawText(self.rect().adjusted(45,0,0,0),Qt.AlignVCenter,self.text())

from PySide6.QtWidgets import QStyledItemDelegate
class Option(QStyledItemDelegate):
    def paint(self,p,o,index):
        p.save();p.setRenderHint(QPainter.Antialiasing)
        r=o.rect.adjusted(3,1,-3,-1)
        selected=bool(o.state & QStyle.State_Selected)
        hover=bool(o.state & QStyle.State_MouseOver)
        p.setPen(Qt.NoPen);p.setBrush(QColor('#dff4ef' if selected else '#edf2f5' if hover else '#ffffff'))
        p.drawRoundedRect(r,6,6)
        p.setPen(QColor('#006756' if selected else '#213541'))
        t=p.fontMetrics().elidedText(index.data(),Qt.ElideRight,r.width()-38)
        p.drawText(r.adjusted(9,0,-22,0),Qt.AlignVCenter,t)
        if selected:symbol('check','#087567').paint(p,r.right()-22,r.center().y()-8,16,16)
        p.restore()
class Drop(QComboBox):
    def __init__(self):
        super().__init__();self.setFixedHeight(40);self.setMinimumWidth(60)
        self.setSizePolicy(QSizePolicy.Ignored,QSizePolicy.Fixed);self.setCursor(Qt.PointingHandCursor)
        self.popup=None
    def paintEvent(self,e):
        p=QPainter(self);p.setRenderHint(QPainter.Antialiasing)
        active=self.hasFocus() or self.popup and self.popup.isVisible()
        p.setPen(QColor('#0d8c79' if active else '#cfdbe1'));p.setBrush(QColor('#ffffff' if self.isEnabled() else '#f5f7f9'))
        p.drawRoundedRect(QRectF(.5,.5,self.width()-1,self.height()-1),9,9)
        p.setPen(QColor('#213644' if self.isEnabled() and self.currentText() else '#667b87'))
        t=self.currentText() or self.placeholderText()
        p.drawText(self.rect().adjusted(13,0,-34,0),Qt.AlignVCenter,p.fontMetrics().elidedText(t,Qt.ElideRight,self.width()-48))
        x=self.width()-19;y=self.height()//2
        p.setPen(QPen(QColor('#536977'),1.7,Qt.SolidLine,Qt.RoundCap))
        p.drawLine(x-4,y-2,x,y+2);p.drawLine(x,y+2,x+4,y-2)
    def mousePressEvent(self,e):
        if e.button()==Qt.LeftButton:
            if self.opened():self.hidePopup()
            else:self.showPopup()
            e.accept()
    def mouseReleaseEvent(self,e):e.accept()
    def wheelEvent(self,e):e.ignore()
    def opened(self):
        return bool(self.popup and not self.popup.isHidden())
    def keyPressEvent(self,e):
        if e.key() in (Qt.Key_Return,Qt.Key_Enter,Qt.Key_Space,Qt.Key_F4):
            self.showPopup();return
        super().keyPressEvent(e)
    def showPopup(self):
        if not self.count() or self.opened():return
        host=self.window()
        if not self.popup:
            # A child overlay does not grab the mouse or create a nested popup window.
            w=self.popup=QListWidget(host)
            w.setItemDelegate(Option(w));w.setMouseTracking(True)
            w.setStyleSheet('QListWidget{font:10.5pt Segoe UI;background:white;border:1px solid #bacbd3;border-radius:10px;padding:4px;outline:none;}')
            w.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff);w.setCursor(Qt.PointingHandCursor)
            w.itemClicked.connect(self.choose);w.itemActivated.connect(self.choose)
            self.fade=QGraphicsOpacityEffect(w);w.setGraphicsEffect(self.fade)
            self.anim=QParallelAnimationGroup(w)
            self.motion=QPropertyAnimation(w,b'pos');self.alpha=QPropertyAnimation(self.fade,b'opacity')
            for anim in (self.motion,self.alpha):
                anim.setDuration(145);anim.setEasingCurve(QEasingCurve.OutCubic);self.anim.addAnimation(anim)
        w=self.popup;w.clear()
        for i in range(self.count()):
            it=QListWidgetItem(self.itemText(i));it.setSizeHint(QSize(0,35));it.setToolTip(it.text());w.addItem(it)
        w.setCurrentRow(self.currentIndex())
        top=self.mapTo(host,QPoint())
        below=host.height()-top.y()-self.height()-10
        above=top.y()-10
        height=35*min(6,self.count())+12
        up=height>below and above>below
        height=min(height,max(above,below))
        point=top+QPoint(0,-height-5 if up else self.height()+5)
        w.resize(self.width(),height);w.move(point)
        self.motion.setStartValue(point+QPoint(0,4 if up else -4));self.motion.setEndValue(point)
        self.alpha.setStartValue(.08);self.alpha.setEndValue(1.)
        w.show();w.raise_();w.setFocus();w.scrollToItem(w.currentItem())
        self.anim.start();QApplication.instance().installEventFilter(self);self.update()
    def choose(self,item):
        if self.opened() and item:
            i=self.popup.row(item);self.hidePopup();self.setFocus();self.setCurrentIndex(i);self.activated.emit(i)
    def hidePopup(self):
        if getattr(self,'popup',None):
            QApplication.instance().removeEventFilter(self)
            self.anim.stop();self.popup.hide()
        self.update()
    def eventFilter(self,obj,e):
        w=getattr(self,'popup',None)
        if not w:return False
        t=e.type()
        if t==QEvent.MouseButtonPress:
            if obj is not self and obj is not w and not (isinstance(obj,QWidget) and w.isAncestorOf(obj)):
                self.hidePopup()
                # The original click must still reach the new field or button.
        elif t==QEvent.NonClientAreaMouseButtonPress or (obj is self.window() and t in (QEvent.WindowDeactivate,QEvent.Resize,QEvent.Close,QEvent.Hide)):
            self.hidePopup()
        elif t==QEvent.KeyPress:
            if e.key() in (Qt.Key_Escape,Qt.Key_F4):
                self.hidePopup();self.setFocus();return True
            if e.key() in (Qt.Key_Tab,Qt.Key_Backtab):
                self.hidePopup();self.setFocus();self.focusNextPrevChild(e.key()==Qt.Key_Tab);return True
            if e.key() in (Qt.Key_Return,Qt.Key_Enter,Qt.Key_Space):
                self.choose(w.currentItem());return True
        return False

def logo():
    pix=QPixmap(256,256); pix.fill(Qt.transparent)
    p=QPainter(pix); p.setRenderHint(QPainter.Antialiasing)
    p.setPen(Qt.NoPen); p.setBrush(QColor('#087567')); p.drawRoundedRect(0,0,256,256,59,59)
    p.setPen(QPen(QColor('white'),18,Qt.SolidLine,Qt.RoundCap))
    for x,h in [(52,37),(90,74),(128,121),(166,74),(204,37)]:
        p.drawLine(x,121-h//2,x,121+h//2)
    p.drawLine(92,168,128,203);p.drawLine(128,203,164,168);p.end()
    return pix

def label(text,kind='sub'):
    w=QLabel(text);w.setTextFormat(Qt.PlainText);w.setObjectName(kind);return w
def btn(t,fn):
    w=QPushButton(t);w.clicked.connect(fn);w.setCursor(Qt.PointingHandCursor);return w
def row(parent,*items):
    r=QHBoxLayout();r.setSpacing(10);parent.addLayout(r)
    for i in items:
        if i is None:r.addStretch()
        elif isinstance(i,tuple):r.addWidget(*i)
        else:r.addWidget(i)
    return r
def combo(items):
    c=Drop();c.addItems(list(items));c.setSizeAdjustPolicy(QComboBox.AdjustToMinimumContentsLengthWithIcon);return c

class Job(QThread):
    progress=Signal(str,int)
    def __init__(self,fn):
        super().__init__();self.fn=fn;self.stop=threading.Event();self.error=None;self.result=None
    def run(self):
        try:self.result=self.fn(self.progress.emit,self.stop)
        except Exception as e:self.error=str(e) or type(e).__name__

class Window(QWidget):
    def __init__(self):
        super().__init__()
        self.setObjectName('main');self.setWindowTitle('Sonora');self.setMinimumWidth(800)
        self.settings=QSettings('Sonora','Desktop')
        self.info=self.local=self.job=None
        self.proxy=''
        self.model_name=self.settings.value('whisperModel','Base')
        if self.model_name not in m.MODELS:self.model_name='Base'
        self.translate_ru=False
        root=QVBoxLayout(self);root.setContentsMargins(18,16,18,18);root.setSpacing(14)
        mark=QLabel();mark.setPixmap(logo().scaled(36,36,Qt.KeepAspectRatio,Qt.SmoothTransformation))
        self.net=btn('Сеть · Windows',self.network);self.net.setIcon(symbol('net'))
        self.speech=btn('Whisper · '+self.model_name,self.speech_settings);self.speech.setIcon(symbol('sound'))
        self.speech.setToolTip('Модель распознавания и перевод текста')
        row(root,mark,label('Sonora','brand'),None,self.speech,self.net)
        self.sheet=QFrame();self.sheet.setObjectName('sheet');root.addWidget(self.sheet)
        box=QVBoxLayout(self.sheet);box.setContentsMargins(16,18,16,16);box.setSpacing(10)
        self.link=QLineEdit();self.link.setClearButtonEnabled(True);self.link.setPlaceholderText('Ссылка на YouTube или запись Twitch')
        self.fetch=btn('Получить',self.inspect)
        self.file=btn('Из файла',self.browse);self.file.setIcon(symbol('folder','#087567'));self.file.setObjectName('file')
        row(box,(self.link,1),self.fetch,self.file)
        self.poster=QLabel();self.poster.setFixedSize(144,81)
        self.title=label('','title');self.title.setWordWrap(True);self.title.setFixedHeight(46)
        self.title.setSizePolicy(QSizePolicy.Ignored,QSizePolicy.Fixed)
        self.meta=label('');self.meta.setSizePolicy(QSizePolicy.Ignored,QSizePolicy.Fixed)
        details=QWidget();v=QVBoxLayout(details);v.setContentsMargins(5,3,0,4);v.setSpacing(1);v.addWidget(self.title);v.addWidget(self.meta)
        row(box,self.poster,(details,1));self.present()
        box.addSpacing(1)
        self.modes=QButtonGroup(self)
        group=QFrame();group.setObjectName('switch');tabs=QHBoxLayout(group);tabs.setContentsMargins(4,4,4,4);tabs.setSpacing(3)
        for i,t in enumerate(['Видео со звуком','Только звук','Только текст']):
            b=QPushButton(t);b.setObjectName('mode');b.setIcon(symbol(['video','sound','text'][i]));b.setCursor(Qt.PointingHandCursor)
            b.setCheckable(True);self.modes.addButton(b,i);tabs.addWidget(b,1)
        box.addWidget(group);self.modes.button(0).setChecked(True)
        self.form=combo([]);self.quality=combo([]);self.qname=label('Качество','head');self.fname=label('Формат','head')
        row(box,(self.fname,1),(self.qname,2))
        row(box,(self.form,1),(self.quality,2))
        self.extra=Toggle('Отдельное аудио');self.audio=combo(m.AUDIO);self.audio.setCurrentIndex(1)
        self.txt=Toggle('Текст в TXT');self.lang=combo(m.LANG)
        self.language=label('Язык речи','head')
        self.lang.setToolTip('Язык исходной речи. Перевод включается отдельно в настройках Whisper.')
        self.lang.currentTextChanged.connect(self.language_changed)
        row(box,(self.extra,4),(self.audio,3),(self.txt,3),self.language,(self.lang,3))
        self.note=label('');self.note.setSizePolicy(QSizePolicy.Ignored,QSizePolicy.Fixed)
        helpbtn=btn('Как работает TXT?',self.explain);helpbtn.setObjectName('help')
        row(box,(self.note,1),helpbtn)
        self.folder=QLineEdit(self.settings.value('folder',str(Path(QStandardPaths.writableLocation(QStandardPaths.DownloadLocation))/'Sonora')))
        self.folder.setReadOnly(True)
        row(box,label('Сохранить в','head'),(self.folder,1),btn('Выбрать…',self.pick))
        self.bar=QProgressBar();self.bar.setFixedHeight(6);self.bar.setTextVisible(False);self.bar.setValue(0);root.addWidget(self.bar)
        self.status=label('Готово к работе');self.status.setWordWrap(True)
        self.go=btn('Скачать',self.start);self.go.setObjectName('primary');self.go.setIcon(symbol('down','white'))
        self.cancel=btn('Остановить',self.abort);self.cancel.hide()
        folder=btn('Открыть папку',self.open_folder);folder.setIcon(symbol('folder'))
        row(root,(self.status,1),folder,self.cancel,self.go)
        self.modes.idClicked.connect(self.mode)
        self.link.returnPressed.connect(self.inspect);self.link.textEdited.connect(self.reset)
        self.form.currentIndexChanged.connect(self.refresh)
        for w in [self.extra,self.txt]:w.toggled.connect(self.update_ui)
        self.quality.currentIndexChanged.connect(self.update_ui)
        self.mode()
        self.resize(862,self.sizeHint().height())
    def reset(self):
        self.info=self.local=None
        self.link.setReadOnly(False);self.link.setClearButtonEnabled(True)
        self.modes.button(0).setEnabled(True)
        self.present()
        self.refresh()
    def mode(self):
        self.kind=self.modes.checkedId()
        self.form.blockSignals(True);self.form.clear()
        self.form.addItems([m.VIDEO,m.AUDIO,['TXT']][self.kind])
        self.form.blockSignals(False);self.refresh()
    def refresh(self):
        self.tracks=[];self.quality.blockSignals(True);self.quality.clear()
        if self.info:
            for t,tracks in m.choices(self.info,self.kind==0,self.form.currentText()):
                sizes=[x.get('filesize') or x.get('filesize_approx') for x in tracks]
                if all(sizes):t+='   ≈ '+m.size(sum(sizes))
                self.quality.addItem(t,len(self.tracks));self.tracks.append(tracks)
        if self.quality.count():self.quality.setCurrentIndex(0)
        else:self.quality.setPlaceholderText('Нет отдельного потока' if self.info else 'После получения ссылки')
        self.quality.setEnabled(bool(self.tracks));self.quality.blockSignals(False);self.update_ui()
    def update_ui(self):
        video=self.kind==0
        self.extra.setVisible(video);self.audio.setVisible(video);self.audio.setEnabled(self.extra.isChecked())
        self.txt.setVisible(self.kind!=2);self.lang.setEnabled(self.kind==2 or self.txt.isChecked());self.language.setEnabled(self.lang.isEnabled())
        self.quality.setVisible(not self.local);self.qname.setVisible(not self.local)
        self.note.setText(('Whisper '+self.model_name+(' · Английский TXT + русский перевод' if self.translate_ru else ' · Текст на языке записи, без перевода.')) if self.lang.isEnabled() else ('Размер указан для загрузки. Видео сохраняется без перекодирования.' if video else 'MP3 - 192 кбит/с. Для исходного AAC выберите M4A.'))
        self.go.setText('Сохранить' if self.local else 'Скачать')
        self.go.setEnabled(bool(self.local or self.quality.count()) and not self.job)
    def browse(self):
        f,_=QFileDialog.getOpenFileName(self,'Открыть медиа','','Медиа (*.mp4 *.mkv *.webm *.mov *.avi *.ts *.m4a *.mp3 *.opus *.ogg *.flac *.wav *.aac *.m4v)')
        if not f:return
        self.reset();self.link.clear();self.local=Path(f)
        self.present()
        self.modes.button(1).setChecked(True);self.modes.button(0).setEnabled(False);self.mode()
    def pick(self):
        f=QFileDialog.getExistingDirectory(self,'Папка для файлов',self.folder.text())
        if f:self.folder.setText(str(Path(f)));self.settings.setValue('folder',self.folder.text())
    def open_folder(self):
        try:
            path=Path(self.folder.text());path.mkdir(parents=True,exist_ok=True)
            QDesktopServices.openUrl(QUrl.fromLocalFile(str(path)))
        except Exception as e:QMessageBox.warning(self,'Папка',str(e))
    def present(self):
        info=self.info or {}
        title=info.get('title') or (self.local.name if self.local else 'Видео, звук или текст')
        self.title.setText(title if len(title)<=82 else title[:79]+'…');self.title.setToolTip(title)
        sec=int(info.get('duration') or 0)
        duration=(f'{sec//3600}:' if sec>=3600 else '')+f'{sec//60%60:02}:{sec%60:02}'
        desc='   ·   '.join(filter(None,[info.get('uploader'),duration if sec else '',info.get('extractor_key')]))
        self.meta.setText(desc if info else ('Файл на компьютере' if self.local else 'Вставьте ссылку и нажмите Enter или откройте файл.'))
        pix=QPixmap(288,162);pix.fill(Qt.transparent)
        p=QPainter(pix);p.setRenderHint(QPainter.Antialiasing)
        clip=QPainterPath();clip.addRoundedRect(QRectF(0,0,288,162),20,20);p.setClipPath(clip)
        img=QPixmap()
        if info.get('_poster') and img.loadFromData(info['_poster']):
            img=img.scaled(288,162,Qt.KeepAspectRatioByExpanding,Qt.SmoothTransformation)
            p.drawPixmap((288-img.width())//2,(162-img.height())//2,img)
        else:
            p.fillRect(pix.rect(),QColor('#e5f3f0'))
            p.setPen(QPen(QColor('#77bbae'),6,Qt.SolidLine,Qt.RoundCap))
            for j,h in enumerate([8,18,11,30,18,38,12,26,8,47,19,32,8,17,29,17,9]):
                p.drawLine(24+j*15,81-h,24+j*15,81+h)
        p.end();pix.setDevicePixelRatio(2);self.poster.setPixmap(pix)
    def language_changed(self):
        if self.lang.currentText()!='Английский':self.translate_ru=False
        self.update_ui()
    def speech_settings(self):
        d=QDialog(self);d.setWindowTitle('Распознавание и перевод');d.setFixedWidth(500)
        v=QVBoxLayout(d);v.setContentsMargins(21,20,21,19);v.setSpacing(12)
        v.addWidget(label('Локальная модель Whisper','title'))
        v.addWidget(label('Все три модели установлены. Выбор сохраняется.'))
        group=QButtonGroup(d)
        for i,(name,desc) in enumerate(m.MODELS.items()):
            b=QPushButton(name+'     '+desc);b.setCheckable(True);b.setCursor(Qt.PointingHandCursor)
            b.setStyleSheet('QPushButton{text-align:left;padding-left:15px;} QPushButton:checked{background:#e2f4ee;color:#006654;border-color:#57ad99;}')
            group.addButton(b,i);b.setChecked(name==self.model_name);v.addWidget(b)
        v.addSpacing(6)
        trans=Toggle('Переводить английскую речь на русский')
        trans.setChecked(self.translate_ru);v.addWidget(trans)
        desc=label('Включает английский язык речи и экспорт TXT. Рядом с оригиналом сохранится перевод .ru.txt. При смене языка или перезапуске перевод отключится.')
        desc.setWordWrap(True);v.addWidget(desc)
        def apply():
            self.model_name=list(m.MODELS)[group.checkedId()]
            self.settings.setValue('whisperModel',self.model_name)
            self.translate_ru=trans.isChecked()
            if self.translate_ru:
                self.lang.setCurrentText('Английский')
                self.txt.setChecked(True)
            self.speech.setText('Whisper · '+self.model_name)
            self.update_ui();d.accept()
        row(v,None,btn('Отмена',d.reject),btn('Применить',apply));d.exec()
    def explain(self):
        d=QDialog(self);d.setWindowTitle('Как работает TXT');d.setFixedWidth(488)
        v=QVBoxLayout(d);v.setContentsMargins(24,22,24,20);v.setSpacing(12)
        for h,t in [
            ('Распознавание на компьютере','Sonora извлекает звук, делит его на отрезки до пяти минут и обрабатывает их выбранной моделью Whisper. Аудио для распознавания остаётся на компьютере.'),
            ('Язык речи','Укажите язык, на котором говорят. Для английского видео выбирайте «Английский». В режиме «Авто» модель сама определяет язык. Ошибочный выбор может вызвать повторы и выдуманные слова.'),
            ('Что будет в файле','TXT содержит речь на исходном языке без таймкодов. В настройках Whisper можно добавить отдельный русский перевод английской речи. Обе модели работают локально и могут ошибаться. Проверьте имена, числа и термины.')]:
            v.addWidget(label(h,'title'));w=label(t);w.setWordWrap(True);v.addWidget(w)
        row(v,None,btn('Понятно',d.accept));d.exec()
    def network(self):
        d=QDialog(self);d.setWindowTitle('Сеть');d.setFixedWidth(540)
        v=QVBoxLayout(d);v.setSpacing(12);v.setContentsMargins(24,22,24,22)
        v.addWidget(label('Подключение','title'))
        mode=combo(['Windows  ·  системная маршрутизация','SOCKS5  ·  DNS через прокси','HTTP','HTTPS'])
        v.addWidget(mode)
        msg=label('Для VPN добавьте этот файл в правила вашего VPN-клиента. Подключение и блокировку при обрыве контролирует сам клиент.')
        msg.setWordWrap(True);v.addWidget(msg)
        path=QLineEdit(sys.executable);path.setReadOnly(True)
        row(v,(path,1),btn('Копировать',lambda:QApplication.clipboard().setText(sys.executable)))
        v.addWidget(label('Прокси на время сеанса','head'))
        host=QLineEdit();host.setPlaceholderText('Адрес сервера')
        port=QLineEdit();port.setPlaceholderText('Порт');port.setFixedWidth(98)
        user=QLineEdit();user.setPlaceholderText('Логин, если нужен')
        pwd=QLineEdit();pwd.setPlaceholderText('Пароль');pwd.setEchoMode(QLineEdit.Password)
        row(v,(host,1),port);row(v,user,pwd)
        schemes=['','socks5h','http','https']
        if self.proxy:
            u=urlsplit(self.proxy);mode.setCurrentIndex(schemes.index(u.scheme));host.setText(u.hostname);port.setText(str(u.port))
            user.setText(unquote(u.username or ''));pwd.setText(unquote(u.password or ''))
        def state():
            for field in [host,port,user,pwd]:field.setEnabled(mode.currentIndex()>0)
        mode.currentIndexChanged.connect(state);state()
        def save():
            value=''
            if mode.currentIndex():
                h=host.text().strip().strip('[]')
                if not h or any(c in h for c in '/@?# ') or not port.text().isascii() or not port.text().isdigit() or len(port.text())>5 or not 1<=int(port.text())<=65535:
                    QMessageBox.warning(d,'Сеть','Введите адрес без протокола и порт от 1 до 65535.');return
                auth=quote(user.text(),safe='')+':'+quote(pwd.text(),safe='')+'@' if user.text() else ''
                if ':' in h:h='['+h+']'
                value=schemes[mode.currentIndex()]+'://'+auth+h+':'+port.text()
                try:urlsplit(value).port
                except ValueError:QMessageBox.warning(d,'Сеть','Проверьте адрес.');return
            if value!=self.proxy:
                self.proxy=value;self.net.setText('Сеть · '+['Windows','SOCKS5','HTTP','HTTPS'][mode.currentIndex()])
                if not self.local:self.reset()
            d.accept()
        row(v,None,btn('Отмена',d.reject),btn('Применить',save));d.exec()
    def inspect(self):
        url=self.link.text().strip()
        if not url:self.link.setFocus();return
        self.reset();self.run(lambda *_:m.inspect_url(url,self.proxy),'Получаю доступные форматы…')
    def start(self):
        args=(Path(self.folder.text()),self.info,self.tracks[self.quality.currentIndex()] if self.tracks else [],self.local,self.form.currentText(),self.audio.currentText() if self.kind==0 and self.extra.isChecked() else None,self.txt.isChecked(),m.LANG[self.lang.currentText()],self.proxy)
        self.settings.setValue('folder',self.folder.text())
        self.run(lambda report,stop:m.export(*args,report,stop,self.model_name,self.translate_ru),'Подготовка…')
    def run(self,fn,msg):
        if self.job:return
        self.job=Job(fn);self.job.progress.connect(self.progress);self.job.finished.connect(self.finish)
        self.sheet.setEnabled(False);self.net.setEnabled(False);self.speech.setEnabled(False);self.go.hide();self.cancel.show();self.cancel.setEnabled(True)
        self.progress(msg,-1);self.job.start()
    def progress(self,s,n):
        self.status.setText(s);self.bar.setRange(0,0 if n<0 else 100);self.bar.setValue(max(0,n))
    def abort(self):
        self.job.stop.set();self.cancel.setEnabled(False);self.status.setText('Останавливаю…')
    def finish(self):
        job=self.job;self.job=None
        self.sheet.setEnabled(True);self.net.setEnabled(True);self.speech.setEnabled(True);self.cancel.hide();self.go.show()
        if job.stop.is_set():self.progress('Остановлено',0)
        elif job.error:
            self.progress('Не удалось завершить операцию',0)
            msg=job.error.replace(self.proxy,'[прокси]') if self.proxy else job.error
            QMessageBox.warning(self,'Sonora',msg[:550])
        elif isinstance(job.result,dict):
            self.info=job.result
            self.present()
            self.refresh();self.progress('Выберите параметры загрузки',0)
        else:
            self.progress('Сохранено   ·   '+' + '.join('RU.TXT' if p.name.endswith('.ru.txt') else p.suffix[1:].upper() for p in job.result),100)
        self.update_ui();job.deleteLater()
    def closeEvent(self,e):
        if self.job:
            self.abort();self.job.finished.connect(self.close,Qt.QueuedConnection);e.ignore()

if __name__=='__main__':
    app=QApplication(sys.argv);app.setStyle('Fusion');app.styleHints().setColorScheme(Qt.ColorScheme.Light)
    app.setStyleSheet(STYLE);app.setWindowIcon(QIcon(logo()))
    if '--icon' in sys.argv:logo().save('Sonora.ico');sys.exit()
    window=Window()
    window.show()
    sys.exit(app.exec())
