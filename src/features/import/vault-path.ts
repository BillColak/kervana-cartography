const KEY = "kervana-vault-path";

export const savedVaultPath = () => localStorage.getItem(KEY) ?? "";
export const rememberVaultPath = (path: string) => localStorage.setItem(KEY, path);

/** Windows' "Copy as path" puts quotes around it. */
export const cleanPath = (path: string) => path.trim().replace(/^"(.*)"$/, "$1");
