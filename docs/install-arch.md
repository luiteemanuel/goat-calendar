# Instalar no Arch / CachyOS

## Opção rápida (local, agora)

Com o binário já em `release/calendar-goat`:

```bash
./scripts/install-arch.sh
```

Isso gera um pacote `.pkg.tar.zst` e instala com `pacman` (entrypoint `calendar-goat` + ícone no menu).

Só o pacote, sem instalar:

```bash
export BUILDDIR="$HOME/.cache/calendar-goat-makepkg"
export PKGDEST="$PWD/release"
cd packaging/arch
makepkg -f
sudo pacman -U ../../release/calendar-goat-0.1.0-1-x86_64.pkg.tar.zst
```

## AUR (quando o repo estiver no GitHub)

Ainda **não** está publicado no AUR. Para publicar:

1. Suba o projeto no GitHub e crie a tag `v0.1.0`
2. Ajuste `url` / `source` em [`packaging/aur/PKGBUILD`](../packaging/aur/PKGBUILD)
3. Crie conta em https://aur.archlinux.org
4. Clone o repositório AUR vazio e envie o PKGBUILD:

```bash
git clone ssh://aur@aur.archlinux.org/calendar-goat.git
cd calendar-goat
# copie packaging/aur/PKGBUILD + .SRCINFO
updpkgsums
makepkg --printsrcinfo > .SRCINFO
git add PKGBUILD .SRCINFO
git commit -m "Initial: calendar-goat 0.1.0"
git push
```

Depois disso, em qualquer Arch/CachyOS:

```bash
yay -S calendar-goat
# ou
paru -S calendar-goat
```

## Variáveis OAuth

O app lê `GOOGLE_CLIENT_ID` e `MICROSOFT_CLIENT_ID` do ambiente.

Para o pacote instalado, você pode criar:

`~/.config/calendar-goat/env`:

```env
GOOGLE_CLIENT_ID=...
MICROSOFT_CLIENT_ID=...
```

(Suporte a esse arquivo pode ser adicionado no app; por enquanto exporte no shell ou use um `.desktop` customizado com `Environment=`.)
