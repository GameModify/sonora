import os, sys, threading, tempfile
from pathlib import Path
if sys.stdout is None: sys.stdout=open(os.devnull,'w')
if sys.stderr is None: sys.stderr=open(os.devnull,'w')
from PySide6.QtWidgets import (QApplication,QWidget,QLabel,QLineEdit,QComboBox,QCheckBox,QPushButton,QProgressBar,QHBoxLayout,QVBoxLayout,QFileDialog,QMessageBox,QDialog,QDialogButtonBox,QFrame,QButtonGroup)
from PySide6.QtGui import QIcon,QDesktopServices,QPainter,QPixmap,QColor,QPen
from PySide6.QtCore import Qt,QThread,Signal,QSettings,QStandardPaths,QUrl,QTimer
import media as m

STYLE="""
QWidget {font: 10.5pt 'Segoe UI'; color:#192e3c;}
QWidget#main,QDialog {background:#f4f6f8;}
QFrame#sheet {background:white;border:1px solid #dfe5e9;border-radius:12px}
QLabel#brand {font:700 17pt 'Segoe UI';letter-spacing:-0.6px}
QLabel#sub {color:#576c7b;font-size:10pt;}
QLabel#head {font-weight:600;}
QLineEdit,QComboBox,QPushButton {background:white;border:1px solid #ced8de;border-radius:6px;padding:7px 12px;min-height:21px;}
QLineEdit:focus,QComboBox:focus {border:1px solid #107568;}
QPushButton {font-weight:600;}
QPushButton:hover {background:#edf4f4;border-color:#97bdb6;}
QPushButton:checked {background:#e2f4ee;color:#006654;border-color:#57ad99;}
QPushButton#primary {background:#087567;color:white;border:1px solid #087567;padding:9px 24px;}
QPushButton#primary:hover {background:#075f55;}
QPushButton:disabled,QPushButton#primary:disabled,QComboBox:disabled {background:#e9eef1;color:#748690;border-color:#e0e7eb;}
QComboBox QAbstractItemView {background:white;selection-background-color:#ddf1ed;selection-color:#104e48;}
QCheckBox {spacing:8px;}
QProgressBar {background:#dae4e7;border:0;border-radius:3px;height:6px;}
QProgressBar::chunk {background:#0b8d78;border-radius:3px;}
"""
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
    c=QComboBox();c.addItems(list(items));c.setSizeAdjustPolicy(QComboBox.AdjustToMinimumContentsLengthWithIcon);return c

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
        self.setObjectName('main');self.setWindowTitle('Sonora');self.setMinimumWidth(720)
        self.settings=QSettings('Sonora','Desktop')
        self.info=self.local=self.job=None
        self.proxy=''
        root=QVBoxLayout(self);root.setContentsMargins(26,21,26,22);root.setSpacing(16)
        mark=QLabel();mark.setPixmap(logo().scaled(38,38,Qt.KeepAspectRatio,Qt.SmoothTransformation))
        self.net=btn('Сеть · Windows',self.network)
        row(root,mark,label('Sonora','brand'),None,self.net)
        self.sheet=QFrame();self.sheet.setObjectName('sheet');root.addWidget(self.sheet)
        box=QVBoxLayout(self.sheet);box.setContentsMargins(22,20,22,22);box.setSpacing(13)
        self.link=QLineEdit();self.link.setClearButtonEnabled(True);self.link.setPlaceholderText('Ссылка на YouTube или запись Twitch')
        self.fetch=btn('Получить',self.inspect)
        self.file=btn('Из файла…',self.browse)
        row(box,(self.link,1),self.fetch,self.file)
        self.title=label('Вставьте ссылку или выберите видео или аудио с компьютера.')
        self.title.setMinimumWidth(0);self.title.setWordWrap(True);box.addWidget(self.title)
        box.addSpacing(5)
        self.modes=QButtonGroup(self)
        buttons=[]
        for i,t in enumerate(['Видео со звуком','Только звук','Только текст']):
            b=QPushButton(t);b.setCheckable(True);self.modes.addButton(b,i);buttons.append((b,1))
        row(box,*buttons);self.modes.button(0).setChecked(True)
        self.form=combo([]);self.quality=combo([]);self.qname=label('Качество','head');self.fname=label('Формат','head')
        row(box,(self.fname,1),(self.qname,2))
        row(box,(self.form,1),(self.quality,2))
        self.extra=QCheckBox('Отдельный аудиофайл');self.audio=combo(m.AUDIO);self.audio.setCurrentIndex(1)
        self.txt=QCheckBox('Расшифровка в TXT');self.lang=combo(m.LANG)
        row(box,self.extra,(self.audio,1),self.txt,(self.lang,1))
        self.note=label('');self.note.setWordWrap(True);box.addWidget(self.note)
        self.folder=QLineEdit(self.settings.value('folder',str(Path(QStandardPaths.writableLocation(QStandardPaths.DownloadLocation))/'Sonora')))
        self.folder.setReadOnly(True)
        row(box,label('Сохранить в','head'),(self.folder,1),btn('Выбрать…',self.pick))
        self.bar=QProgressBar();self.bar.setFixedHeight(6);self.bar.setTextVisible(False);self.bar.setValue(0);root.addWidget(self.bar)
        self.status=label('Готово к работе');self.status.setWordWrap(True)
        self.go=btn('Скачать',self.start);self.go.setObjectName('primary')
        self.cancel=btn('Остановить',self.abort);self.cancel.hide()
        row(root,(self.status,1),btn('Открыть папку',self.open_folder),self.cancel,self.go)
        self.modes.idClicked.connect(self.mode)
        self.link.returnPressed.connect(self.inspect);self.link.textEdited.connect(self.reset)
        self.form.currentIndexChanged.connect(self.refresh)
        for w in [self.extra,self.txt]:w.toggled.connect(self.update_ui)
        self.quality.currentIndexChanged.connect(self.update_ui)
        self.mode()
        self.resize(790,self.sizeHint().height())
    def reset(self):
        self.info=self.local=None
        self.link.setReadOnly(False);self.link.setClearButtonEnabled(True)
        self.modes.button(0).setEnabled(True)
        self.title.setText('YouTube  /  Twitch     ·     Нажмите Enter, чтобы получить список потоков.')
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
        self.quality.blockSignals(False);self.update_ui()
    def update_ui(self):
        video=self.kind==0
        self.extra.setVisible(video);self.audio.setVisible(video);self.audio.setEnabled(self.extra.isChecked())
        self.txt.setVisible(self.kind!=2);self.lang.setEnabled(self.kind==2 or self.txt.isChecked())
        self.quality.setVisible(not self.local);self.qname.setVisible(not self.local)
        self.note.setText('Whisper Base распознаёт речь на компьютере. Для точности выберите язык.' if self.lang.isEnabled() else ('Размер указан для загрузки. Видео сохраняется без перекодирования.' if video else 'MP3 - 192 кбит/с. Для исходного AAC выберите M4A.'))
        self.go.setText('Сохранить' if self.local else 'Скачать')
        self.go.setEnabled(bool(self.local or self.quality.count()) and not self.job)
    def browse(self):
        f,_=QFileDialog.getOpenFileName(self,'Открыть медиа','','Медиа (*.mp4 *.mkv *.webm *.mov *.avi *.ts *.m4a *.mp3 *.opus *.ogg *.flac *.wav *.aac *.m4v)')
        if not f:return
        self.reset();self.link.clear();self.local=Path(f)
        self.title.setText('Файл  ·  '+self.local.name)
        self.modes.button(1).setChecked(True);self.modes.button(0).setEnabled(False);self.mode()
    def pick(self):
        f=QFileDialog.getExistingDirectory(self,'Папка для файлов',self.folder.text())
        if f:self.folder.setText(str(Path(f)));self.settings.setValue('folder',self.folder.text())
    def open_folder(self):
        try:
            path=Path(self.folder.text());path.mkdir(parents=True,exist_ok=True)
            QDesktopServices.openUrl(QUrl.fromLocalFile(str(path)))
        except Exception as e:QMessageBox.warning(self,'Папка',str(e))
    def network(self):
        d=QDialog(self);d.setWindowTitle('Подключение');d.setMinimumWidth(490)
        v=QVBoxLayout(d);v.setSpacing(14);v.setContentsMargins(22,22,22,22)
        v.addWidget(label('Маршрутизация через Windows','head'))
        msg=label('Для раздельного туннелирования добавьте этот EXE в VPN-клиент. Подключение и блокировку трафика при обрыве контролирует VPN-клиент.')
        msg.setWordWrap(True);v.addWidget(msg)
        path=QLineEdit(sys.executable);path.setReadOnly(True)
        row(v,(path,1),btn('Копировать',lambda:QApplication.clipboard().setText(sys.executable)))
        v.addWidget(label('Прокси на время сеанса   ·   необязательно','head'))
        proxy=QLineEdit(self.proxy);proxy.setPlaceholderText('socks5h://127.0.0.1:1080  или  http://адрес:порт')
        proxy.setEchoMode(QLineEdit.PasswordEchoOnEdit);v.addWidget(proxy)
        buttons=QDialogButtonBox(QDialogButtonBox.Ok|QDialogButtonBox.Cancel);buttons.accepted.connect(d.accept);buttons.rejected.connect(d.reject);v.addWidget(buttons)
        if d.exec() and self.proxy!=proxy.text().strip():
            self.proxy=proxy.text().strip();self.net.setText('Сеть · Прокси' if self.proxy else 'Сеть · Windows')
            if not self.local:self.reset()
    def inspect(self):
        url=self.link.text().strip()
        if not url:self.link.setFocus();return
        self.reset();self.run(lambda *_:m.inspect_url(url,self.proxy),'Получаю доступные форматы…')
    def start(self):
        args=(Path(self.folder.text()),self.info,self.tracks[self.quality.currentIndex()] if self.tracks else [],self.local,self.form.currentText(),self.audio.currentText() if self.kind==0 and self.extra.isChecked() else None,self.txt.isChecked(),m.LANG[self.lang.currentText()],self.proxy)
        self.settings.setValue('folder',self.folder.text())
        self.run(lambda report,stop:m.export(*args,report,stop),'Подготовка…')
    def run(self,fn,msg):
        if self.job:return
        self.job=Job(fn);self.job.progress.connect(self.progress);self.job.finished.connect(self.finish)
        self.sheet.setEnabled(False);self.net.setEnabled(False);self.go.hide();self.cancel.show();self.cancel.setEnabled(True)
        self.progress(msg,-1);self.job.start()
    def progress(self,s,n):
        self.status.setText(s);self.bar.setRange(0,0 if n<0 else 100);self.bar.setValue(max(0,n))
    def abort(self):
        self.job.stop.set();self.cancel.setEnabled(False);self.status.setText('Останавливаю…')
    def finish(self):
        job=self.job;self.job=None
        self.sheet.setEnabled(True);self.net.setEnabled(True);self.cancel.hide();self.go.show()
        if job.stop.is_set():self.progress('Остановлено',0)
        elif job.error:
            self.progress('Не удалось завершить операцию',0)
            msg=job.error.replace(self.proxy,'[прокси]') if self.proxy else job.error
            QMessageBox.warning(self,'Sonora',msg[:550])
        elif isinstance(job.result,dict):
            self.info=job.result
            self.title.setText('   ·   '.join(str(x) for x in [self.info.get('title','')[:85],self.info.get('duration_string')] if x))
            self.refresh();self.progress('Выберите параметры загрузки',0)
        else:
            self.progress('Сохранено   ·   '+' + '.join(p.suffix[1:].upper() for p in job.result),100)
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
