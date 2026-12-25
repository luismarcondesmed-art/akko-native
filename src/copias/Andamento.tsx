import { Acao } from "../Acao";
import type { ControleCopias } from "./useCopias";

/** A leitura do teclado inteiro em curso, com o botão que a cancela. */
export function Andamento({ controle: k }: { controle: ControleCopias }) {
  if (!k.operacao) return null;
  return (
    <div className="andamento">
      <progress aria-label="Leitura do teclado" value={k.terminando ? 1 : k.progresso?.feitos ?? 0} max={k.progresso?.total ?? 1} />
      <span>
        {k.terminando ? (k.operacao === "criar" ? "Salvando" : "Comparando")
          : k.cancelando ? "Cancelando"
            : k.progresso ? `${k.progresso.feitos} de ${k.progresso.total}` : "Começando"}
      </span>
      <Acao pode={!k.terminando && !k.cancelando} aoClicar={k.cancelar}>Cancelar</Acao>
    </div>
  );
}

/** Dito antes de toda cópia. */
export function AvisoDeSenha({ pasta }: { pasta?: string }) {
  return (
    <>
      O arquivo não é protegido: quem tiver acesso a ele consegue descobrir a senha.
      {pasta && /onedrive/i.test(pasta) && " A pasta das cópias está no OneDrive, então a cópia também vai para a nuvem."}
    </>
  );
}
