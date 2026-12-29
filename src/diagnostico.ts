import { invoke, isTauri } from "@tauri-apps/api/core";

export interface Diagnostico {
  /** O serviço que destrava o receptor está rodando. */
  servico: boolean;
  /** As versões e o fim dos dois históricos. */
  texto: string;
}

/** No navegador comum, `?semservico` mostra o aviso. */
export const lerDiagnostico = (): Promise<Diagnostico> =>
  isTauri() ? invoke("diagnostico") : Promise.resolve({ servico: !new URLSearchParams(location.search).has("semservico"), texto: "Registros simulados\n" });
