import { useRef } from "react";
import { BotaoAtualizar } from "./atualizacao/BotaoAtualizar";
import type { Atualizacao } from "./atualizacao/useAtualizacao";
import { version } from "../package.json";
import licencaPoppins from "./fontes/OFL.txt?raw";

export function Sobre({ atualizacao }: { atualizacao: Atualizacao }) {
  const { situacao: s, procurar } = atualizacao;
  const podeProcurar = ["parada", "emDia", "procurando"].includes(s.tipo) || (s.tipo === "falhou" && !s.versao);
  const janela = useRef<HTMLDialogElement>(null);
  return (
    <>
      <button type="button" className="texto" onClick={() => janela.current?.showModal()}>Sobre</button>
      <dialog ref={janela} aria-labelledby="sobre-titulo">
        <h2 id="sobre-titulo">Akko Native {version}</h2>
        <div className="procurar">
          {podeProcurar ? (
            <button type="button" className="botao" aria-disabled={s.tipo === "procurando"} onClick={() => void procurar()}>Procurar atualização</button>
          ) : <BotaoAtualizar atualizacao={atualizacao} />}
          <span role="status">{s.tipo === "procurando" ? "Procurando" : s.tipo === "emDia" ? "Você já tem a versão mais nova." : s.tipo === "falhou" ? s.texto : null}</span>
        </div>
        <p>Ao abrir, o app pergunta ao GitHub se há versão nova. Só instala quando você pede, e baixa só os arquivos que mudaram.</p>
        <p>
          Aplicativo não oficial para o teclado Akko 5087 V3. Não é feito, apoiado nem revisado pela Akko.
        </p>
        <p>
          Os textos usam a fonte Poppins, © 2020 The Poppins Project Authors, sob a licença SIL Open Font License 1.1.
        </p>
        <details>
          <summary>Ler a licença da Poppins</summary>
          <pre lang="en" tabIndex={0}>{licencaPoppins}</pre>
        </details>
        <form method="dialog"><button className="botao">Fechar</button></form>
      </dialog>
    </>
  );
}
