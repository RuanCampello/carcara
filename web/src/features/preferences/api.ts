/** what a backup has, which only replaces what is there once every asset is known */
export type RestoreReport = {
  trades: number;
  criteria: number;
  unknown_assets: string[];
  unknown_events: string[];
};

/** answers null when the file is not a backup */
export async function restoreBackup(file: File, preview: boolean): Promise<RestoreReport | null> {
  const response = await fetch(`/api/restore?preview=${preview}`, { method: "POST", body: file });
  if (response.status === 422) return null;
  if (!response.ok) throw new Error(`POST /api/restore answered ${response.status}`);
  return response.json();
}
