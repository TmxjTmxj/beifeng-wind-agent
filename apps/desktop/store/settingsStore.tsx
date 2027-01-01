import { createContext, ReactNode, useContext, useEffect, useMemo, useState } from "react";
import { desktopApi } from "../services/desktopApi";

export type SettingsData = {
  provider: string;
  model: string;
  baseUrl: string;
  apiKey: string;
  ragServiceUrl: string;
  ragDbPath: string;
  ragAutoStart: boolean;
  knowledgeBasePath: string;
  knowledgeGraphPath: string;
  memoryPath: string;
  memoryEnabled: boolean;
  reportsPath: string;
  theme: "dark" | "light";
  language: "zh-CN" | "en-US";
  sidebarCollapsed: boolean;
  inspectorVisible: boolean;
  requireHumanConfirmation: boolean;
  connectorsEnabled: boolean;
};

export const DEFAULT_SETTINGS: SettingsData = {
  provider: "deepseek-compatible",
  model: "Qwen3-Coder-Next",
  baseUrl: "",
  apiKey: "",
  ragServiceUrl: "http://127.0.0.1:8787",
  ragDbPath: "beifeng/data/wind.sqlite",
  ragAutoStart: false,
  knowledgeBasePath: "beifeng/knowledge/knowledge_base",
  knowledgeGraphPath: "beifeng/knowledge/knowledge_graph/wind_fault_graph.json",
  memoryPath: "beifeng/memory",
  memoryEnabled: false,
  reportsPath: "beifeng/reports/generated",
  theme: "dark",
  language: "zh-CN",
  sidebarCollapsed: false,
  inspectorVisible: true,
  requireHumanConfirmation: true,
  connectorsEnabled: false,
};

const STORAGE_KEY = "beifeng-agent-settings";
type PersistedSettingsData = Omit<SettingsData, "apiKey">;

type SettingsStore = {
  settings: SettingsData;
  updateSettings: (patch: Partial<SettingsData>) => void;
  resetSettings: () => void;
  getSettingsJson: () => string;
  importSettingsJson: (json: string) => { ok: boolean; errors: string[] };
  syncToDisk: () => Promise<void>;
};

const SettingsContext = createContext<SettingsStore | null>(null);

function loadSettings(): SettingsData {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<SettingsData>;
      delete parsed.apiKey;
      return { ...DEFAULT_SETTINGS, ...parsed, apiKey: "" };
    }
  } catch {
    localStorage.removeItem(STORAGE_KEY);
  }
  return { ...DEFAULT_SETTINGS };
}

function withoutSecrets(data: SettingsData): PersistedSettingsData {
  const { apiKey: _apiKey, ...persisted } = data;
  return persisted;
}

function saveLocal(data: SettingsData) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(withoutSecrets(data)));
  } catch { /* quota exceeded */ }
}

/** Write model credentials to the Tauri backend's settings.json + secrets.json on disk */
async function syncCredentialsToDisk(s: SettingsData) {
  try {
    await desktopApi.saveModelCredential(
      s.provider,
      s.model,
      s.baseUrl,
      "DEEPSEEK_API_KEY",
      s.apiKey,
    );
  } catch {
    // In browser preview mode this silently fails — that's expected
  }
}

async function syncSettingsToDisk(s: SettingsData) {
  try {
    const disk = await desktopApi.readSettingsJson();
    const data = { ...(disk.data ?? {}) };
    data["model.provider"] = s.provider;
    data["model.name"] = s.model;
    data["model.base_url"] = s.baseUrl;
    data["model.api_key_env"] = "DEEPSEEK_API_KEY";
    data["credentials.mode"] = "local-file";
    data["rag.service_url"] = s.ragServiceUrl;
    data["rag.db_path"] = s.ragDbPath;
    data["paths.knowledge_base"] = s.knowledgeBasePath;
    data["paths.knowledge_graph"] = s.knowledgeGraphPath;
    data["paths.memory"] = s.memoryPath;
    data["paths.reports"] = s.reportsPath;
    data["safety.require_human_confirmation"] = s.requireHumanConfirmation;
    await desktopApi.writeSettingsJson(JSON.stringify(data, null, 2));
    await syncCredentialsToDisk(s);
  } catch {
    // Browser preview mode or a temporarily unavailable backend.
  }
}

export function SettingsProvider({ children }: { children: ReactNode }) {
  const [settings, setSettings] = useState<SettingsData>(loadSettings);
  const [loadedFromDisk, setLoadedFromDisk] = useState(false);

  // On mount, try to load from Tauri disk file (beifeng/config/settings.json + secrets.json)
  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const [diskSettings, diskSecrets] = await Promise.all([
          desktopApi.readSettingsJson(),
          desktopApi.readSecretsJson(),
        ]);
        if (cancelled) return;
        // Only merge if we got real data (not fallback mock)
        const data = diskSettings?.data as Record<string, unknown> | undefined;
        const secrets = diskSecrets?.data as Record<string, unknown> | undefined;
        if (data && Object.keys(data).length > 5) {
          const fromDisk: Partial<SettingsData> = {};
          const s = (key: string) => (typeof data[key] === "string" ? String(data[key]) : "");
          if (s("model.provider")) fromDisk.provider = s("model.provider");
          if (s("model.name")) fromDisk.model = s("model.name");
          if (s("model.base_url")) {
            const url = s("model.base_url");
            fromDisk.baseUrl = url.startsWith("${") ? "" : url;
          }
          if (s("rag.service_url")) fromDisk.ragServiceUrl = s("rag.service_url");
          if (s("rag.db_path")) fromDisk.ragDbPath = s("rag.db_path");
          if (s("paths.knowledge_base")) fromDisk.knowledgeBasePath = s("paths.knowledge_base");
          if (s("paths.knowledge_graph")) fromDisk.knowledgeGraphPath = s("paths.knowledge_graph");
          if (s("paths.memory")) fromDisk.memoryPath = s("paths.memory");
          if (s("paths.reports")) fromDisk.reportsPath = s("paths.reports");
          // API key from secrets file
          if (secrets && typeof secrets.DEEPSEEK_API_KEY === "string" && secrets.DEEPSEEK_API_KEY) {
            fromDisk.apiKey = secrets.DEEPSEEK_API_KEY as string;
          }
          setSettings((prev) => {
            const next = { ...prev, ...fromDisk };
            saveLocal(next);
            return next;
          });
        }
      } catch {
        // not in Tauri mode — that's fine
      }
      setLoadedFromDisk(true);
    })();
    return () => { cancelled = true; };
  }, []);

  const syncToDisk = async () => {
    await syncSettingsToDisk(settings);
  };

  const updateSettings = (patch: Partial<SettingsData>) => {
    setSettings((prev) => {
      const next = { ...prev, ...patch };
      saveLocal(next);
      if (
        "provider" in patch ||
        "model" in patch ||
        "baseUrl" in patch ||
        "apiKey" in patch ||
        "ragServiceUrl" in patch ||
        "ragDbPath" in patch ||
        "knowledgeBasePath" in patch ||
        "knowledgeGraphPath" in patch ||
        "memoryPath" in patch ||
        "reportsPath" in patch ||
        "requireHumanConfirmation" in patch
      ) {
        syncSettingsToDisk(next);
      }
      return next;
    });
  };

  const resetSettings = () => {
    localStorage.removeItem(STORAGE_KEY);
    setSettings({ ...DEFAULT_SETTINGS });
    saveLocal({ ...DEFAULT_SETTINGS });
  };

  const getSettingsJson = () => JSON.stringify(withoutSecrets(settings), null, 2);

  const importSettingsJson = (json: string): { ok: boolean; errors: string[] } => {
    try {
      const parsed = JSON.parse(json) as Partial<SettingsData>;
      const errors: string[] = [];
      if (parsed.theme && !["dark", "light"].includes(parsed.theme)) errors.push("theme must be 'dark' or 'light'");
      if (parsed.language && !["zh-CN", "en-US"].includes(parsed.language)) errors.push("language must be 'zh-CN' or 'en-US'");
      if (errors.length > 0) return { ok: false, errors };
      const importedApiKey = typeof parsed.apiKey === "string" ? parsed.apiKey : undefined;
      delete parsed.apiKey;
      const next = { ...settings, ...parsed };
      if (importedApiKey) next.apiKey = importedApiKey;
      setSettings(next);
      saveLocal(next);
      syncSettingsToDisk(next);
      return { ok: true, errors: [] };
    } catch (e) {
      return { ok: false, errors: [(e as Error).message] };
    }
  };

  // Once disk settings are loaded, ensure credentials are in sync
  useEffect(() => {
    if (loadedFromDisk && settings.apiKey) {
      syncSettingsToDisk(settings);
    }
  }, [loadedFromDisk]);

  const value = useMemo<SettingsStore>(
    () => ({ settings, updateSettings, resetSettings, getSettingsJson, importSettingsJson, syncToDisk }),
    [settings, loadedFromDisk],
  );

  return <SettingsContext.Provider value={value}>{children}</SettingsContext.Provider>;
}

export function useSettings() {
  const context = useContext(SettingsContext);
  if (!context) throw new Error("useSettings must be used inside SettingsProvider");
  return context;
}
