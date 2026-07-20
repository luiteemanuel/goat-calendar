# Calendar Goat

Agenda **desktop** multi-conta para Linux (Tauri 2 + React). Une Google Calendar, Microsoft/Outlook (OAuth ou feed ICS) numa grade só — **somente leitura**, com cores por conta, conflitos e notificações.

Versão atual: **0.3.0**

---

## O que você precisa

| Conta | Forma recomendada |
|--------|-------------------|
| Gmail / Google Workspace | OAuth Google (Client ID) |
| Outlook **corporativo** (sem admin da empresa) | Link **ICS** publicado |
| Hotmail / Outlook **pessoal** | OAuth Microsoft **ou** ICS |
| Outlook corporativo com TI liberando app | OAuth Microsoft |

SMTP **não** funciona — o app lê calendário, não e-mail.

---

## 1. Requisitos (Arch / CachyOS)

```bash
# Rust + Node
rustup default stable   # ou: sudo pacman -S rust
sudo pacman -S --needed nodejs npm

# Dependências nativas do Tauri
sudo pacman -S --needed \
  webkit2gtk-4.1 base-devel curl wget openssl \
  appmenu-gtk-module libappindicator-gtk3 librsvg
```

---

## 2. Clonar e instalar deps

```bash
cd ~/Documents/calendar-goat   # ou onde estiver o repo
npm install
```

---

## 3. Rodar em desenvolvimento

```bash
npm run tauri dev
```

Abre o app com hot-reload. Sem Client IDs configurados, entra em modo demo.

---

## 4. Build de produção

**Importante:** use o CLI do Tauri (embute o frontend). Não use só `cargo build --release` — o binário fica sem UI e tenta abrir `localhost:1420`.

```bash
# evita /tmp cheio no CachyOS
export CARGO_TARGET_DIR="$HOME/.cache/calendar-goat-target"
export TMPDIR="$HOME/.cache/calendar-goat-tmp"
mkdir -p "$TMPDIR" "$CARGO_TARGET_DIR"

npx tauri build --bundles deb
```

Binário gerado em:

```text
$HOME/.cache/calendar-goat-target/release/calendar-goat
```

Copie para a pasta do projeto:

```bash
cp -f "$CARGO_TARGET_DIR/release/calendar-goat" release/calendar-goat
chmod +x release/calendar-goat
```

### Rodar sem instalar

```bash
pkill -x calendar-goat 2>/dev/null || true
./release/calendar-goat
```

### Instalar no sistema (menu + `/usr/bin/calendar-goat`)

```bash
# com o binário já em release/calendar-goat
./scripts/install-arch.sh
```

Ou manualmente:

```bash
cp -f release/calendar-goat packaging/arch/calendar-goat.bin
cp -f src/assets/goat-icon.png packaging/arch/calendar-goat.png
export BUILDDIR="$HOME/.cache/calendar-goat-makepkg"
export PKGDEST="$PWD/release"
cd packaging/arch && makepkg -f
sudo pacman -U ../release/calendar-goat-0.3.0-1-x86_64.pkg.tar.zst
```

Detalhes: [docs/install-arch.md](docs/install-arch.md).

---

## 5. Configurar Google Calendar

### 5.1 Google Cloud

1. Abra [Google Cloud Console](https://console.cloud.google.com/)
2. Crie/selecione um projeto
3. Ative a **Google Calendar API**:  
   https://console.cloud.google.com/apis/library/calendar-json.googleapis.com
4. **APIs e serviços → Credenciais → Criar credenciais → ID do cliente OAuth**
5. Tipo: **Aplicativo para computador (Desktop)** (preferível)  
   - Se for tipo **Web**, anote também o **Client secret** e cadastre o redirect:  
     `http://127.0.0.1:17432/callback`
6. Em **Público-alvo / Audience** (app em teste): adicione o e-mail Google como usuário de teste
7. Baixe o JSON (`client_secret_….json`) ou copie o Client ID

### 5.2 No Calendar Goat

1. Abra o app → **Contas** (ou **Gerenciar**)
2. **Importar JSON do Google** (se tiver o arquivo em Downloads / pasta do projeto)  
   **ou** cole Client ID (+ Client Secret se for Web) → **Salvar IDs**
3. **Entrar com Google** → autorize no browser → volta sozinho

Pronto: a conta aparece na sidebar.

---

## 6. Configurar Outlook / Microsoft

### Opção A — ICS (recomendado sem admin da empresa)

Funciona com calendário **publicado** do Outlook (corporativo ou pessoal).

1. No Outlook na web (ou desktop): publique o calendário / “Publicar calendário”
2. Copie o link que termina em **`.ics`** (não use o `.html`)
   - Exemplo:  
     `https://outlook.office365.com/owa/calendar/.../calendar.ics`
3. No Calendar Goat → **Contas**
4. Nome (ex.: `Outlook trabalho`) + cole a URL `.ics`
5. **Adicionar calendário ICS**

O app baixa os eventos (somente leitura). Sync automático a cada ~10 min, ou clique em **Sync**.

> A empresa às vezes demora alguns minutos para atualizar o próprio arquivo `.ics` após criar uma reunião.

### Opção B — OAuth Microsoft (precisa liberação / admin em muitos tenants)

1. [Entra → Registros de aplicativo](https://entra.microsoft.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade)
2. **Novo registro** → nome `Calendar Goat`
3. **Authentication**
   - Allow public client flows = **Yes**
   - Platform **Mobile and desktop** + redirect:  
     `http://127.0.0.1:17432/callback`
4. **API permissions** → Microsoft Graph (Delegated): `User.Read`, `Calendars.Read`  
   - Em tenant corporativo travado: um **admin** precisa de **Grant admin consent**
5. Overview → copie:
   - **Application (client) ID**
   - **Directory (tenant) ID** (se for “Single tenant / My organization only”)
6. No app → Contas → cole Client ID (+ Tenant se single-tenant) → **Salvar IDs**
7. **Entrar com Microsoft**

Se aparecer “Need admin approval”, use a **Opção A (ICS)** ou peça consentimento ao TI.

Mais detalhes: [docs/oauth-setup.md](docs/oauth-setup.md).

---

## 7. Onde ficam os dados

| O quê | Caminho |
|--------|---------|
| Config (Client IDs) | `~/.config/calendar-goat/config.json` |
| Cache SQLite | `~/.local/share/calendar-goat/calendar.db` |
| Tokens OAuth | keyring + fallback `~/.local/share/calendar-goat/tokens/` |

Não rode o app com `sudo` — arquivos ficam donos de `root` e travam depois.

---

## 8. Uso do app

- Views: **Dia / Semana / Mês**
- Sidebar: liga/desliga contas e calendários; cores por conta
- **Sync**: atualiza Google / Microsoft / ICS
- Conflitos: eventos sobrepostos destacados
- Atalhos: `←` `→` navegar · `t` = hoje

---

## 9. Problemas comuns

| Sintoma | O que fazer |
|---------|-------------|
| Connection refused / `localhost:1420` | Rebuild com `npx tauri build` (frontend não embutido) |
| Google: Calendar API disabled | Ative a API no projeto Cloud e espere 1–2 min |
| Google: `client_secret` inválido | Use o par Client ID + secret do **mesmo** JSON |
| Microsoft: Need admin approval | Use feed **ICS** ou peça Grant admin consent |
| Microsoft: Tenant not found | Tenant ID errado — copie de novo no Overview ou use o domínio (`empresa.com.br`) |
| ICS não atualiza na hora | Clique **Sync**; Outlook pode atrasar o `.ics` |
| App trava ao abrir Contas | Use build ≥ 0.2.1 (sync no focus limitado) |

---

## 10. Scripts úteis

```bash
# Dev
npm run tauri dev

# Release + pacote Arch
npx tauri build --bundles deb
cp -f "$HOME/.cache/calendar-goat-target/release/calendar-goat" release/calendar-goat
./scripts/install-arch.sh
```

---

## Licença

MIT (veja o pacote Arch / projeto).
# goat-calendar
