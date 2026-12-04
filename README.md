# Orion Package Integrator (`orion-pkg`)

Suíte leve e nativa para Linux criada originalmente para o **Orion OS** que permite **instalar, integrar ao desktop e remover por completo** aplicativos distribuídos como pacotes soltos (`.deb`, `.rpm`, `.AppImage`, `.tar.*`, `.zip` e `.7z`) sem interferir no gerenciador de pacotes do sistema base.

## Componentes

| Binário | Linguagem | Função |
| --- | --- | --- |
| `orion-install` | Rust puro (zero crates externas) | Extrai o pacote em `/opt/<app>`, detecta executável principal, configura `chrome-sandbox` quando necessário, cria wrapper com `LD_LIBRARY_PATH` (ou symlink) em `/usr/local/bin/<app>`, instala o melhor ícone, gera atalho `.desktop` e grava um manifesto em `/var/lib/orion-apps/<app>.manifest`. |
| `orion-remove` | Rust puro (zero crates externas) | Lê o manifesto em `/var/lib/orion-apps/<app>.manifest` e remove apenas os arquivos pertencentes àquele aplicativo (`/opt/<app>`, binário, `.desktop`, ícone e manifesto), atualizando os caches do desktop. |
| `orion-apps-manager` | C++17 + Qt 6 Widgets | Painel gráfico para listar aplicativos instalados pelo `orion-install`, consultar tamanho em disco/caminhos, instalar novos pacotes e desinstalar com autenticação via Polkit (`pkexec`). |

Inclui ainda:
- Política **Polkit** (`br.com.quarkapps.orion-pkg.policy`) para autenticação gráfica (`pkexec`).
- Menu de botão direito no **Dolphin (KDE Plasma 6 / KF6)** para instalar pacotes com um clique.
- Atalhos `.desktop`, associações **MIME** e ícones.

---

## Formatos suportados

- `.deb` (via `ar` + `tar` / `bsdtar`, lendo o nome oficial do campo `Package:` em `control`)
- `.rpm` (via `bsdtar` ou `7z`)
- `.AppImage` (via `--appimage-extract` ou fallback com `7z`, usando `AppRun`)
- `.tar.gz`, `.tgz`, `.tar.xz`, `.txz`, `.tar.bz2`, `.tbz2`, `.tar.zst`, `.tar`
- `.zip` (via `unzip` ou `bsdtar`)
- `.7z` (via `7z`)

---

## Dependências

### Para compilar
- **CLI (`orion-install` e `orion-remove`)**: `rustc`
- **Painel gráfico (`orion-apps-manager`)**: `g++` (C++17), `pkg-config` e headers do **Qt 6 Widgets**

Exemplos por distribuição:

```bash
# Debian / Ubuntu
sudo apt install rustc g++ pkg-config qt6-base-dev

# Fedora
sudo dnf install rust gcc-c++ pkgconf-pkg-config qt6-qtbase-devel

# Arch Linux
sudo pacman -S rust gcc pkgconf qt6-base
```

### Em tempo de execução (conforme os formatos que desejar instalar)
- `tar`, `binutils` (`ar`, para `.deb`), `libarchive-tools` / `bsdtar` (para `.rpm` e fallback geral), `unzip` (para `.zip`), `p7zip` / `7z` (para `.7z` e fallback), `polkit` (`pkexec`, para elevação gráfica).

---

## Compilação e Instalação

### Compilar e instalar tudo (CLI + Painel Qt 6 + Polkit + Integração Desktop)
```bash
git clone https://github.com/Filliall/orion-pkg.git
cd orion-pkg
sudo ./install.sh
```

### Apenas compilar (sem instalar, não precisa de `sudo`)
```bash
./install.sh --build-only
# Os binários serão gerados em ./build/
```

### Instalar somente os utilitários CLI (sem Qt 6)
```bash
sudo ./install.sh --no-gui
```

### Via `Makefile`
```bash
make build            # compila tudo em ./build/
make cli              # compila apenas orion-install e orion-remove
sudo make install     # compila e instala no sistema (respeita PREFIX e DESTDIR)
sudo make uninstall   # remove a suíte sem apagar os apps já instalados
```

---

## Uso

### Linha de comando
```bash
# Instalar um pacote
sudo orion-install ./aplicativo.deb
sudo orion-install ./programa.AppImage
sudo orion-install ./pacote.rpm
sudo orion-install ./ferramenta.tar.xz

# Listar aplicativos instalados via orion-install
orion-install --list
# ou
orion-remove

# Remover completamente um aplicativo instalado
sudo orion-remove <nome-do-app>
```

### Interface gráfica
Abra **Gerenciador de Apps Orion** no menu de aplicativos ou execute:
```bash
orion-apps-manager
# ou abrir já apontando para um pacote:
orion-apps-manager --install ./aplicativo.deb
```

No **KDE Plasma 6 / Dolphin**, basta clicar com o botão direito em um arquivo `.deb`, `.rpm`, `.AppImage`, `.tar.*`, `.zip` ou `.7z` e escolher **Instalar com Orion OS (orion-install)**.

---

## Estrutura do repositório

```text
orion-pkg/
├── src/
│   ├── orion_install.rs                 # Instalador CLI em Rust
│   ├── orion_remove.rs                  # Desinstalador CLI em Rust
│   └── orion_apps_manager.cpp           # Painel gráfico Qt 6 em C++17
├── desktop/
│   ├── orion-apps-manager.desktop       # Atalho do painel no menu
│   ├── orion-install.desktop            # Associação MIME de pacotes
│   └── orion-install-servicemenu.desktop # Menu de contexto do Dolphin (KF6)
├── polkit/
│   └── br.com.quarkapps.orion-pkg.policy # Política pkexec
├── mime/
│   ├── orion-packages.xml               # Definições MIME (.deb, .rpm)
│   └── orion-aur.xml                    # Definições MIME (.aur, PKGBUILD)
├── assets/
│   ├── orion-logo.png
│   └── orion-logo-512.png
├── install.sh                           # Build & install portável
├── uninstall.sh                         # Remoção limpa da suíte
├── Makefile
├── LICENSE
└── README.md
```

---

## Como funciona o isolamento

Cada aplicativo instalado pelo `orion-install` fica contido em:
- Arquivos do programa: `/opt/<slug>`
- Executável / wrapper no `PATH`: `/usr/local/bin/<slug>`
- Atalho do menu: `/usr/share/applications/orion-<slug>.desktop`
- Ícone: `/usr/share/pixmaps/<slug>.{svg,png}`
- Manifesto de controle: `/var/lib/orion-apps/<slug>.manifest`

Dessa forma, o `orion-remove` e o `orion-apps-manager` sabem exatamente o que remover sem tocar em nenhum arquivo do sistema operacional.

---

## Licença

Distribuído sob a licença **MIT** — livre para uso, modificação e redistribuição, desde que mantidos o aviso de copyright e os créditos originais de **Fabio Lopes (QuarkApps)**. Veja o arquivo [LICENSE](LICENSE) para mais detalhes.
