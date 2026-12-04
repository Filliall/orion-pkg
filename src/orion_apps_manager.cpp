#include <QApplication>
#include <QDir>
#include <QDirIterator>
#include <QFile>
#include <QFileDialog>
#include <QFileInfo>
#include <QFont>
#include <QFrame>
#include <QHBoxLayout>
#include <QIcon>
#include <QLabel>
#include <QLineEdit>
#include <QListWidget>
#include <QMainWindow>
#include <QMessageBox>
#include <QPlainTextEdit>
#include <QProcess>
#include <QPushButton>
#include <QStandardPaths>
#include <QTextStream>
#include <QTimer>
#include <QVBoxLayout>
#include <QWidget>

struct OrionApp {
    QString slug;
    QString displayName;
    QString comment;
    QString installDir;
    QString binLink;
    QString desktopFile;
    QString iconPath;
    qint64 sizeBytes = 0;
};

static const QString MANIFEST_DIR = QStringLiteral("/var/lib/orion-apps");

static qint64 computeDirSize(const QString &path) {
    QFileInfo info(path);
    if (!info.exists()) return 0;
    if (info.isFile() && !info.isSymLink()) return info.size();
    qint64 total = 0;
    QDirIterator it(path, QDir::Files | QDir::NoDotAndDotDot | QDir::Hidden | QDir::System,
                    QDirIterator::Subdirectories);
    while (it.hasNext()) {
        it.next();
        QFileInfo fi = it.fileInfo();
        if (!fi.isSymLink()) total += fi.size();
    }
    return total;
}

static QString formatSize(qint64 bytes) {
    if (bytes <= 0) return QStringLiteral("—");
    const double kb = 1024.0;
    const double mb = kb * 1024.0;
    const double gb = mb * 1024.0;
    if (bytes >= gb) return QString::number(bytes / gb, 'f', 2) + " GiB";
    if (bytes >= mb) return QString::number(bytes / mb, 'f', 1) + " MiB";
    if (bytes >= kb) return QString::number(bytes / kb, 'f', 0) + " KiB";
    return QString::number(bytes) + " B";
}

static QString parseKeyValue(const QString &content, const QString &key) {
    const QString prefix = key + '=';
    const QStringList lines = content.split('\n');
    for (const QString &raw : lines) {
        QString line = raw.trimmed();
        if (line.startsWith(prefix)) {
            QString val = line.mid(prefix.size()).trimmed();
            if ((val.startsWith('"') && val.endsWith('"')) ||
                (val.startsWith('\'') && val.endsWith('\''))) {
                val = val.mid(1, val.size() - 2);
            }
            return val;
        }
    }
    return {};
}

static QList<OrionApp> loadInstalledApps() {
    QList<OrionApp> apps;
    QDir dir(MANIFEST_DIR);
    if (!dir.exists()) return apps;

    const QFileInfoList files = dir.entryInfoList(QStringList() << QStringLiteral("*.manifest"),
                                                  QDir::Files, QDir::Name);
    for (const QFileInfo &fi : files) {
        QFile f(fi.absoluteFilePath());
        if (!f.open(QIODevice::ReadOnly | QIODevice::Text)) continue;
        const QString content = QString::fromUtf8(f.readAll());

        OrionApp app;
        app.slug = fi.completeBaseName();
        app.installDir = parseKeyValue(content, QStringLiteral("INSTALL_DIR"));
        app.binLink = parseKeyValue(content, QStringLiteral("BIN_LINK"));
        app.desktopFile = parseKeyValue(content, QStringLiteral("DESKTOP_FILE"));
        app.iconPath = parseKeyValue(content, QStringLiteral("ICON_PATH"));
        app.displayName = app.slug;

        if (!app.desktopFile.isEmpty() && QFile::exists(app.desktopFile)) {
            QFile df(app.desktopFile);
            if (df.open(QIODevice::ReadOnly | QIODevice::Text)) {
                const QString dcontent = QString::fromUtf8(df.readAll());
                const QString n = parseKeyValue(dcontent, QStringLiteral("Name"));
                const QString c = parseKeyValue(dcontent, QStringLiteral("Comment"));
                if (!n.isEmpty()) app.displayName = n;
                if (!c.isEmpty()) app.comment = c;
            }
        }
        if (!app.installDir.isEmpty()) {
            app.sizeBytes = computeDirSize(app.installDir);
        }
        apps.append(app);
    }
    return apps;
}

class OrionAppsWindow : public QMainWindow {
public:
    explicit OrionAppsWindow(const QString &initialPackage = {}, QWidget *parent = nullptr)
        : QMainWindow(parent) {
        setWindowTitle(QStringLiteral("Gerenciador de Apps Orion"));
        resize(760, 560);

        QIcon appIcon = QIcon::fromTheme(QStringLiteral("orion-logo"));
        if (appIcon.isNull() && QFile::exists(QStringLiteral("/usr/share/pixmaps/orion-logo.png"))) {
            appIcon = QIcon(QStringLiteral("/usr/share/pixmaps/orion-logo.png"));
        }
        if (!appIcon.isNull()) setWindowIcon(appIcon);

        auto *central = new QWidget(this);
        auto *mainLayout = new QVBoxLayout(central);
        mainLayout->setContentsMargins(14, 14, 14, 14);
        mainLayout->setSpacing(10);

        // Cabecalho
        auto *headerLayout = new QHBoxLayout();
        auto *logoLabel = new QLabel(central);
        if (!appIcon.isNull()) {
            logoLabel->setPixmap(appIcon.pixmap(40, 40));
        }
        auto *titleBox = new QVBoxLayout();
        titleBox->setSpacing(2);
        auto *titleLabel = new QLabel(QStringLiteral("Gerenciador de Apps — Orion OS"), central);
        QFont tf = titleLabel->font();
        tf.setPointSize(tf.pointSize() + 4);
        tf.setBold(true);
        titleLabel->setFont(tf);
        auto *subLabel = new QLabel(
            QStringLiteral("Gerencia somente programas instalados com o orion-install (.deb, .rpm, .tar.*, .zip, .7z, .AppImage)"),
            central);
        subLabel->setWordWrap(true);
        titleBox->addWidget(titleLabel);
        titleBox->addWidget(subLabel);

        headerLayout->addWidget(logoLabel);
        headerLayout->addSpacing(8);
        headerLayout->addLayout(titleBox, 1);
        mainLayout->addLayout(headerLayout);

        // Barra de busca e botoes superiores
        auto *topBar = new QHBoxLayout();
        searchEdit_ = new QLineEdit(central);
        searchEdit_->setPlaceholderText(QStringLiteral("Filtrar aplicativos instalados..."));
        searchEdit_->setClearButtonEnabled(true);

        installBtn_ = new QPushButton(QIcon::fromTheme(QStringLiteral("list-add")),
                                      QStringLiteral("Instalar Pacote..."), central);
        refreshBtn_ = new QPushButton(QIcon::fromTheme(QStringLiteral("view-refresh")),
                                      QStringLiteral("Atualizar"), central);

        topBar->addWidget(searchEdit_, 1);
        topBar->addWidget(installBtn_);
        topBar->addWidget(refreshBtn_);
        mainLayout->addLayout(topBar);

        // Lista de aplicativos
        listWidget_ = new QListWidget(central);
        listWidget_->setIconSize(QSize(36, 36));
        listWidget_->setAlternatingRowColors(true);
        listWidget_->setSpacing(4);
        mainLayout->addWidget(listWidget_, 1);

        // Detalhes do app selecionado + botao remover
        auto *detailFrame = new QFrame(central);
        detailFrame->setFrameShape(QFrame::StyledPanel);
        auto *detailLayout = new QHBoxLayout(detailFrame);
        detailLabel_ = new QLabel(QStringLiteral("Selecione um aplicativo da lista para ver detalhes ou remover."), detailFrame);
        detailLabel_->setWordWrap(true);
        detailLabel_->setTextInteractionFlags(Qt::TextSelectableByMouse);

        removeBtn_ = new QPushButton(QIcon::fromTheme(QStringLiteral("edit-delete")),
                                     QStringLiteral("Remover Aplicativo"), detailFrame);
        removeBtn_->setEnabled(false);

        detailLayout->addWidget(detailLabel_, 1);
        detailLayout->addWidget(removeBtn_);
        mainLayout->addWidget(detailFrame);

        // Log de operacoes
        logBox_ = new QPlainTextEdit(central);
        logBox_->setReadOnly(true);
        logBox_->setMaximumHeight(130);
        logBox_->setPlaceholderText(QStringLiteral("Saida do orion-install / orion-remove..."));
        mainLayout->addWidget(logBox_);

        statusLabel_ = new QLabel(central);
        mainLayout->addWidget(statusLabel_);

        setCentralWidget(central);

        connect(searchEdit_, &QLineEdit::textChanged, this, [this](const QString &) { populateList(); });
        connect(refreshBtn_, &QPushButton::clicked, this, [this]() { reloadApps(); });
        connect(installBtn_, &QPushButton::clicked, this, [this]() { chooseAndInstallPackage(); });
        connect(removeBtn_, &QPushButton::clicked, this, [this]() { removeSelectedApp(); });
        connect(listWidget_, &QListWidget::currentRowChanged, this, [this](int) { updateDetails(); });

        reloadApps();

        if (!initialPackage.isEmpty()) {
            QTimer::singleShot(150, this, [this, initialPackage]() {
                installPackageFile(initialPackage);
            });
        }
    }

private:
    void setBusy(bool busy) {
        busy_ = busy;
        installBtn_->setEnabled(!busy);
        refreshBtn_->setEnabled(!busy);
        listWidget_->setEnabled(!busy);
        removeBtn_->setEnabled(!busy && currentSelectedApp() != nullptr);
    }

    void reloadApps() {
        allApps_ = loadInstalledApps();
        populateList();
    }

    void populateList() {
        const QString filter = searchEdit_->text().trimmed().toLower();
        listWidget_->clear();
        visibleIndices_.clear();

        for (int i = 0; i < allApps_.size(); ++i) {
            const OrionApp &a = allApps_[i];
            if (!filter.isEmpty() &&
                !a.displayName.toLower().contains(filter) &&
                !a.slug.toLower().contains(filter)) {
                continue;
            }
            visibleIndices_.append(i);

            QIcon icon;
            if (!a.iconPath.isEmpty() && QFile::exists(a.iconPath)) {
                icon = QIcon(a.iconPath);
            }
            if (icon.isNull()) {
                icon = QIcon::fromTheme(a.iconPath.isEmpty() ? QStringLiteral("application-x-executable") : a.iconPath,
                                        QIcon::fromTheme(QStringLiteral("application-x-executable")));
            }

            const QString label = QStringLiteral("%1  (%2)  —  %3\n%4")
                                      .arg(a.displayName, a.slug, formatSize(a.sizeBytes), a.installDir);
            auto *item = new QListWidgetItem(icon, label, listWidget_);
            item->setSizeHint(QSize(0, 50));
        }

        if (allApps_.isEmpty()) {
            statusLabel_->setText(QStringLiteral("Nenhum aplicativo instalado via orion-install no momento."));
        } else {
            statusLabel_->setText(
                QStringLiteral("%1 aplicativo(s) instalado(s) via orion-install (exibindo %2).")
                    .arg(allApps_.size())
                    .arg(visibleIndices_.size()));
        }
        updateDetails();
    }

    const OrionApp *currentSelectedApp() const {
        int row = listWidget_->currentRow();
        if (row < 0 || row >= visibleIndices_.size()) return nullptr;
        return &allApps_[visibleIndices_[row]];
    }

    void updateDetails() {
        const OrionApp *app = currentSelectedApp();
        if (!app) {
            detailLabel_->setText(QStringLiteral("Selecione um aplicativo da lista para ver detalhes ou remover."));
            removeBtn_->setEnabled(false);
            return;
        }
        detailLabel_->setText(
            QStringLiteral("<b>%1</b> (%2) — %3<br>Pasta: %4<br>Comando: %5")
                .arg(app->displayName.toHtmlEscaped(),
                     app->slug.toHtmlEscaped(),
                     formatSize(app->sizeBytes),
                     app->installDir.toHtmlEscaped(),
                     app->binLink.toHtmlEscaped()));
        removeBtn_->setEnabled(!busy_);
    }

    void runPrivilegedTool(const QString &toolPath, const QStringList &args, const QString &actionDesc) {
        if (busy_) return;
        setBusy(true);
        logBox_->clear();
        logBox_->appendPlainText(QStringLiteral("==> %1...").arg(actionDesc));
        statusLabel_->setText(actionDesc + QStringLiteral("..."));

        auto *proc = new QProcess(this);
        proc->setProcessChannelMode(QProcess::MergedChannels);

        connect(proc, &QProcess::readyReadStandardOutput, this, [this, proc]() {
            const QString out = QString::fromUtf8(proc->readAllStandardOutput());
            logBox_->appendPlainText(out.trimmed());
        });

        connect(proc, &QProcess::finished, this, [this, proc, toolPath, args, actionDesc](int exitCode, QProcess::ExitStatus) {
            proc->deleteLater();
            // Atualiza menu do KDE Plasma 6 para o usuario atual (/opt/kf6/bin ou /usr/bin)
            QString kbuild = QStandardPaths::findExecutable(QStringLiteral("kbuildsycoca6"));
            if (kbuild.isEmpty() && QFile::exists(QStringLiteral("/opt/kf6/bin/kbuildsycoca6"))) {
                kbuild = QStringLiteral("/opt/kf6/bin/kbuildsycoca6");
            }
            if (!kbuild.isEmpty()) QProcess::startDetached(kbuild, {});

            setBusy(false);
            reloadApps();

            if (exitCode == 0) {
                statusLabel_->setText(actionDesc + QStringLiteral(" — concluido com sucesso!"));
                QMessageBox::information(this, QStringLiteral("Orion OS"),
                                         actionDesc + QStringLiteral("\n\nOperacao concluida com sucesso!"));
            } else if (exitCode == 126 || exitCode == 127) {
                statusLabel_->setText(QStringLiteral("Autenticacao cancelada ou falhou."));
                QString konsoleBin = QStandardPaths::findExecutable(QStringLiteral("konsole"));
                if (konsoleBin.isEmpty() && QFile::exists(QStringLiteral("/opt/kf6/bin/konsole"))) {
                    konsoleBin = QStringLiteral("/opt/kf6/bin/konsole");
                }
                if (!konsoleBin.isEmpty() &&
                    QMessageBox::question(
                        this, QStringLiteral("Autenticacao Polkit"),
                        QStringLiteral("A autenticacao grafica nao foi concluida.\nDeseja executar no terminal (Konsole com sudo)?")) == QMessageBox::Yes) {
                    QStringList kargs;
                    kargs << QStringLiteral("--hold") << QStringLiteral("-e")
                          << QStringLiteral("sudo") << toolPath << args;
                    QProcess::startDetached(konsoleBin, kargs);
                }
            } else {
                statusLabel_->setText(QStringLiteral("Erro ao executar operacao (codigo %1).").arg(exitCode));
                QMessageBox::warning(this, QStringLiteral("Erro — Orion OS"),
                                     QStringLiteral("A operacao terminou com erro (codigo %1).\nVerifique o log abaixo.").arg(exitCode));
            }
        });

        const QString pkexecPath = QStandardPaths::findExecutable(QStringLiteral("pkexec"));
        if (!pkexecPath.isEmpty()) {
            QStringList pkArgs;
            pkArgs << toolPath << args;
            proc->start(pkexecPath, pkArgs);
        } else {
            proc->start(toolPath, args);
        }
    }

    void chooseAndInstallPackage() {
        const QString filter = QStringLiteral(
            "Pacotes Suportados (*.deb *.rpm *.tar.gz *.tgz *.tar.xz *.txz *.tar.bz2 *.tbz2 *.tar.zst *.tar *.zip *.7z *.AppImage *.appimage);;Todos os Arquivos (*)");
        const QString file = QFileDialog::getOpenFileName(
            this, QStringLiteral("Selecionar pacote para instalar com orion-install"),
            QDir::homePath(), filter);
        if (!file.isEmpty()) {
            installPackageFile(file);
        }
    }

    void installPackageFile(const QString &filePath) {
        QFileInfo fi(filePath);
        if (!fi.exists() || !fi.isFile()) {
            QMessageBox::warning(this, QStringLiteral("Arquivo nao encontrado"),
                                 QStringLiteral("Nao foi possivel localizar o pacote:\n%1").arg(filePath));
            return;
        }
        const auto reply = QMessageBox::question(
            this, QStringLiteral("Instalar com Orion OS"),
            QStringLiteral("Deseja instalar o pacote abaixo usando o orion-install?\n\nArquivo: %1\nPasta: %2")
                .arg(fi.fileName(), fi.absolutePath()));
        if (reply != QMessageBox::Yes) return;

        runPrivilegedTool(QStringLiteral("/usr/bin/orion-install"),
                          QStringList() << fi.absoluteFilePath(),
                          QStringLiteral("Instalando %1").arg(fi.fileName()));
    }

    void removeSelectedApp() {
        const OrionApp *app = currentSelectedApp();
        if (!app) return;

        const QString details = QStringLiteral(
            "Deseja remover COMPLETAMENTE o aplicativo '%1'?\n\n"
            "Serao apagados somente os arquivos deste aplicativo:\n"
            "  • Pasta: %2\n"
            "  • Comando: %3\n"
            "  • Atalho: %4\n"
            "  • Icone: %5\n\n"
            "Nenhum pacote do sistema base sera afetado.")
            .arg(app->displayName, app->installDir, app->binLink, app->desktopFile, app->iconPath);

        if (QMessageBox::warning(this, QStringLiteral("Confirmar Remocao"),
                                 details, QMessageBox::Yes | QMessageBox::No,
                                 QMessageBox::No) != QMessageBox::Yes) {
            return;
        }

        runPrivilegedTool(QStringLiteral("/usr/bin/orion-remove"),
                          QStringList() << app->slug,
                          QStringLiteral("Removendo %1").arg(app->displayName));
    }

    QList<OrionApp> allApps_;
    QList<int> visibleIndices_;
    QLineEdit *searchEdit_ = nullptr;
    QPushButton *installBtn_ = nullptr;
    QPushButton *refreshBtn_ = nullptr;
    QPushButton *removeBtn_ = nullptr;
    QListWidget *listWidget_ = nullptr;
    QLabel *detailLabel_ = nullptr;
    QPlainTextEdit *logBox_ = nullptr;
    QLabel *statusLabel_ = nullptr;
    bool busy_ = false;
};

int main(int argc, char *argv[]) {
    QApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("orion-apps-manager"));
    app.setApplicationDisplayName(QStringLiteral("Gerenciador de Apps Orion"));
    app.setApplicationVersion(QStringLiteral("2.0.1"));

    QString initialPkg;
    const QStringList args = app.arguments();
    for (int i = 1; i < args.size(); ++i) {
        if (args[i] == QStringLiteral("--version") || args[i] == QStringLiteral("-v")) {
            QTextStream(stdout) << "orion-apps-manager 2.0.1 (Orion OS Mintaka)\n";
            return 0;
        }
        if (args[i] == QStringLiteral("--install") && i + 1 < args.size()) {
            initialPkg = args[++i];
        } else if (!args[i].startsWith('-')) {
            initialPkg = args[i];
        }
    }

    OrionAppsWindow win(initialPkg);
    win.show();
    return app.exec();
}
