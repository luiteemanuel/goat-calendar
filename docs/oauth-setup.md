# Setup OAuth / calendários — Calendar Goat

O app é **desktop**. Contas entram por OAuth (browser) ou por link **ICS** (Outlook publicado).

## Google

1. Google Cloud → ative **Calendar API**
2. Credenciais → OAuth **Desktop** (ou Web + secret + redirect `http://127.0.0.1:17432/callback`)
3. Contas no app → Importar JSON / cole Client ID (+ secret se Web)
4. **Entrar com Google**

## Outlook sem admin (ICS) — recomendado corporativo

1. Publique o calendário no Outlook e copie a URL **`.ics`**
2. Contas → nome + URL → **Adicionar calendário ICS**
3. Sync periódico (~10 min) ou botão **Sync**

## Microsoft OAuth (Hotmail / work com TI)

1. Entra → app registration
2. Authentication → public client **Yes** + redirect `http://127.0.0.1:17432/callback`
3. Permissions: `User.Read`, `Calendars.Read` (+ admin consent se o tenant exigir)
4. Cole Application (client) ID (+ Tenant se single-tenant)
5. **Entrar com Microsoft**

## Config

`~/.config/calendar-goat/config.json` ou painel **Contas**.

Passo a passo completo de build/install: [README.md](../README.md).
