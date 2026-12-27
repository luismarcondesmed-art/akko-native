import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Estado, Fonte } from "./tipos";

export const fonteTauri: Fonte = {
  async acompanhar(aoMudar) {
    // Escuta antes de perguntar, para não perder uma mudança entre os dois.
    const parar = await listen<Estado>("estado-teclado", (e) => aoMudar(e.payload));
    try {
      aoMudar(await invoke<Estado>("estado_teclado"));
    } catch (e) {
      parar();
      throw e;
    }
    return parar;
  },
  reler: () => invoke("reler_teclado"),
  catalogo: () => invoke("catalogo_luz"),
  gravarLuz: (alvo, mudanca) => invoke("gravar_luz", { alvo, mudanca }),
  gravarPerfil: (numero) => invoke("gravar_perfil", { numero }),
  gravarSono: (mudanca) => invoke("gravar_sono", { mudanca }),
  gravarDebounce: (valor) => invoke("gravar_debounce", { valor }),
  desfazer: (alvo) => invoke("desfazer", { alvo }),
  voltarAoOriginal: (alvo) => invoke("voltar_ao_original", { alvo }),
  catalogoTeclas: () => invoke("catalogo_teclas"),
  lerTeclas: (perfil) => invoke("ler_teclas", { perfil }),
  gravarTecla: (perfil, indice, valor) => invoke("gravar_tecla", { perfil, indice, valor }),
  desfazerTecla: (perfil, indice) => invoke("desfazer_tecla", { perfil, indice }),
  restaurarTecla: (perfil, indice) => invoke("restaurar_tecla", { perfil, indice }),
  voltarTeclaAoOriginal: (perfil, indice) => invoke("voltar_tecla_ao_original", { perfil, indice }),
  lerCores: (padrao) => invoke("ler_cores", { padrao }),
  gravarCores: (padrao, cores) => invoke("gravar_cores", { padrao, cores }),
  desfazerCores: (padrao) => invoke("desfazer_cores", { padrao }),
  voltarCoresAoOriginal: (padrao) => invoke("voltar_cores_ao_original", { padrao }),
  lerMacros: () => invoke("ler_macros"),
  gravarMacro: (indice, macro, cienteDoRisco) => invoke("gravar_macro", { indice, macro, cienteDoRisco }),
  gravarMacroDeNovo: (indice) => invoke("gravar_macro_de_novo", { indice }),
  desfazerMacro: (indice) => invoke("desfazer_macro", { indice }),
  voltarMacroAoOriginal: (indice) => invoke("voltar_macro_ao_original", { indice }),
  limparMacro: (indice) => invoke("limpar_macro", { indice }),
  nomearMacro: (indice, nome) => invoke("nomear_macro", { indice, nome }),
  criarCopia: () => invoke("criar_copia"),
  compararCopia: (arquivo) => invoke("comparar_copia", { arquivo }),
  cancelarCopia: () => invoke("cancelar_copia"),
  listarCopias: () => invoke("listar_copias"),
  abrirCopia: (arquivo) => invoke("abrir_copia", { arquivo }),
};
