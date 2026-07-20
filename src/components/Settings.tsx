import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import type { Account, AppConfig, Provider } from "../lib/types";
import "./Settings.css";

interface DeviceCodePayload {
  userCode: string;
  verificationUri: string;
  message: string;
  expiresIn: number;
  deviceCode?: string;
  interval?: number;
}

interface Props {
  open: boolean;
  config: AppConfig | null;
  accounts: Account[];
  connecting: boolean;
  onClose: () => void;
  onSave: (
    google: string,
    googleSecret: string,
    microsoft: string,
    microsoftTenant: string,
  ) => Promise<void>;
  onImportGoogleJson: () => Promise<void>;
  onConnect: (provider: Provider) => void;
  onAddIcs: (url: string, name: string) => Promise<void>;
  onRemove: (id: string) => void;
  onOpenUrl: (url: string) => void;
}

export function Settings({
  open,
  config,
  accounts,
  connecting,
  onClose,
  onSave,
  onImportGoogleJson,
  onConnect,
  onAddIcs,
  onRemove,
  onOpenUrl,
}: Props) {
  const [google, setGoogle] = useState("");
  const [googleSecret, setGoogleSecret] = useState("");
  const [microsoft, setMicrosoft] = useState("");
  const [microsoftTenant, setMicrosoftTenant] = useState("");
  const [icsUrl, setIcsUrl] = useState("");
  const [icsName, setIcsName] = useState("");
  const [saving, setSaving] = useState(false);
  const [importing, setImporting] = useState(false);
  const [addingIcs, setAddingIcs] = useState(false);
  const [device, setDevice] = useState<DeviceCodePayload | null>(null);

  useEffect(() => {
    if (open && config) {
      setGoogle(config.googleClientId ?? "");
      setGoogleSecret(config.googleClientSecret ?? "");
      setMicrosoft(config.microsoftClientId ?? "");
      setMicrosoftTenant(config.microsoftTenantId ?? "");
    }
  }, [open, config]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<DeviceCodePayload>("oauth-device-code", (event) => {
      setDevice(event.payload);
    }).then((fn) => {
      unlisten = fn;
    });
    const onCustom = (e: Event) => {
      const detail = (e as CustomEvent<DeviceCodePayload>).detail;
      if (detail?.userCode) setDevice(detail);
    };
    window.addEventListener("cg-device-code", onCustom);
    return () => {
      unlisten?.();
      window.removeEventListener("cg-device-code", onCustom);
    };
  }, []);

  useEffect(() => {
    if (!connecting) setDevice(null);
  }, [connecting]);

  if (!open) return null;

  const canGoogle = Boolean(google.trim());
  const canMicrosoft = Boolean(microsoft.trim());

  return (
    <div className="cg-settings-backdrop" onClick={onClose} role="presentation">
      <div
        className="cg-settings"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Contas e configurações"
      >
        <header className="cg-settings-head">
          <div>
            <h2>Contas</h2>
            <p>App desktop — Google / Microsoft OAuth ou link ICS do Outlook.</p>
          </div>
          <button type="button" className="cg-ghost" onClick={onClose}>
            Fechar
          </button>
        </header>

        {device && (
          <section className="cg-device-banner">
            <h3>Código Microsoft</h3>
            <p className="cg-device-code">{device.userCode}</p>
            <p>
              No navegador que abriu, digite esse código e escolha a conta
              Hotmail. O app desktop continua aqui aguardando.
            </p>
            <button
              type="button"
              className="cg-linkish"
              onClick={() => onOpenUrl(device.verificationUri)}
            >
              Abrir página de login de novo
            </button>
          </section>
        )}

        <section className="cg-settings-block">
          <h3>1. Conectar no app</h3>
          <p className="cg-settings-lead">
            <strong>Google:</strong> OAuth no browser.
            <br />
            <strong>Outlook corporativo (sem admin):</strong> cole o link{" "}
            <code>.ics</code> abaixo.
            <br />
            <strong>Microsoft OAuth:</strong> só se a TI liberar o app.
          </p>
          <div className="cg-settings-actions">
            <button
              type="button"
              className="cg-primary"
              disabled={!canGoogle || connecting}
              onClick={() => onConnect("google")}
            >
              {connecting ? "Aguardando…" : "Entrar com Google"}
            </button>
            <button
              type="button"
              className="cg-primary"
              disabled={!canMicrosoft || connecting}
              onClick={() => onConnect("microsoft")}
            >
              {connecting ? "Aguardando…" : "Entrar com Microsoft"}
            </button>
          </div>

          <label className="cg-field" style={{ marginTop: "1rem" }}>
            <span>Nome do calendário ICS</span>
            <input
              value={icsName}
              onChange={(e) => setIcsName(e.target.value)}
              placeholder="Outlook trabalho"
              autoComplete="off"
            />
          </label>
          <label className="cg-field">
            <span>URL do calendário (.ics — não .html)</span>
            <input
              value={icsUrl}
              onChange={(e) => setIcsUrl(e.target.value)}
              placeholder="https://outlook.office365.com/.../calendar.ics"
              autoComplete="off"
            />
          </label>
          <button
            type="button"
            className="cg-primary"
            disabled={addingIcs || !icsUrl.trim()}
            onClick={async () => {
              setAddingIcs(true);
              try {
                await onAddIcs(icsUrl.trim(), icsName.trim());
                setIcsUrl("");
              } finally {
                setAddingIcs(false);
              }
            }}
          >
            {addingIcs ? "Baixando ICS…" : "Adicionar calendário ICS"}
          </button>
        </section>

        <section className="cg-settings-block">
          <h3>Contas conectadas</h3>
          {accounts.length === 0 ? (
            <p className="cg-empty">Nenhuma ainda.</p>
          ) : (
            <ul className="cg-settings-accounts">
              {accounts.map((a) => (
                <li key={a.id}>
                  <span
                    className="cg-dot"
                    style={{ background: a.color }}
                    aria-hidden
                  />
                  <div>
                    <strong>{a.email}</strong>
                    <span>
                      {a.provider === "google"
                        ? "Google"
                        : a.provider === "ics"
                          ? "ICS"
                          : "Microsoft"}
                      {a.needsReauth ? " · reconectar" : ""}
                    </span>
                  </div>
                  <button type="button" onClick={() => onRemove(a.id)}>
                    Remover
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>

        <section className="cg-settings-block">
          <h3>2. Client IDs (uma vez só)</h3>
          <p className="cg-settings-lead">
            Salvos em <code>~/.config/calendar-goat/config.json</code>.
          </p>
          <p className="cg-settings-warn">
            Google: use o JSON do Console (Importar) + Calendar API ligada.
            <br />
            Microsoft (Entra → Authentication):
            <br />
            1) Allow public client flows = <strong>Yes</strong>
            <br />
            2) Add platform “Mobile and desktop” e redirect:
            <br />
            <code>http://127.0.0.1:17432/callback</code>
            <br />
            3) Se for “My organization only”, cole o Tenant ID abaixo.
          </p>

          <label className="cg-field">
            <span>Google Client ID</span>
            <input
              value={google}
              onChange={(e) => setGoogle(e.target.value)}
              placeholder="xxxxx.apps.googleusercontent.com"
              autoComplete="off"
            />
          </label>

          <label className="cg-field">
            <span>Google Client Secret</span>
            <input
              value={googleSecret}
              onChange={(e) => setGoogleSecret(e.target.value)}
              placeholder="GOCSPX-..."
              autoComplete="off"
              type="password"
            />
            <div className="cg-settings-actions">
              <button
                type="button"
                className="cg-ghost"
                disabled={importing || connecting}
                onClick={async () => {
                  setImporting(true);
                  try {
                    await onImportGoogleJson();
                  } finally {
                    setImporting(false);
                  }
                }}
              >
                {importing ? "Importando…" : "Importar JSON do Google"}
              </button>
              <button
                type="button"
                className="cg-linkish"
                onClick={() =>
                  onOpenUrl("https://console.cloud.google.com/apis/credentials")
                }
              >
                Abrir Google Cloud Console
              </button>
            </div>
          </label>

          <label className="cg-field">
            <span>Microsoft Application (client) ID</span>
            <input
              value={microsoft}
              onChange={(e) => setMicrosoft(e.target.value)}
              placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"
              autoComplete="off"
            />
          </label>

          <label className="cg-field">
            <span>Microsoft Directory (tenant) ID</span>
            <input
              value={microsoftTenant}
              onChange={(e) => setMicrosoftTenant(e.target.value)}
              placeholder="obrigatório se for “My organization only”"
              autoComplete="off"
            />
            <button
              type="button"
              className="cg-linkish"
              onClick={() =>
                onOpenUrl(
                  "https://entra.microsoft.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade",
                )
              }
            >
              Abrir Microsoft Entra
            </button>
          </label>

          <button
            type="button"
            className="cg-ghost"
            disabled={saving}
            onClick={async () => {
              setSaving(true);
              try {
                await onSave(google, googleSecret, microsoft, microsoftTenant);
              } finally {
                setSaving(false);
              }
            }}
          >
            {saving ? "Salvando…" : "Salvar IDs"}
          </button>
        </section>
      </div>
    </div>
  );
}
