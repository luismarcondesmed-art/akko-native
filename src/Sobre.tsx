import { useRef, useState } from "react";
import { BotaoAtualizar } from "./atualizacao/BotaoAtualizar";
import type { Atualizacao } from "./atualizacao/useAtualizacao";
import { lerDiagnostico, type Diagnostico } from "./diagnostico";
import { version } from "../package.json";
import licencaPoppins from "./fontes/OFL.txt?raw";

export function Sobre({ atualizacao }: { atualizacao: Atualizacao }) {
  const { situacao: s, procurar } = atualizacao;
  const podeProcurar = ["parada", "emDia", "procurando"].includes(s.tipo) || (s.tipo === "falhou" && !s.versao);
  const janela = useRef<HTMLDialogElement>(null);
  const [diagnostico, setDiagnostico] = useState<Diagnostico | null>(null);
  const [copia, setCopia] = useState<string | null>(null);
  const abrir = () => {
    setCopia(null);
    janela.current?.showModal();
    lerDiagnostico().then(setDiagnostico, () => setDiagnostico(null));
  };
  const copiar = async () => {
    try {
      // De novo: algo pode ter acontecido com a janela aberta.
      await navigator.clipboard.writeText((await lerDiagnostico()).texto);
      setCopia("Copiados. Cole onde quiser.");
    } catch {
      setCopia("Não foi possível copiar os registros.");
    }
  };
  return (
    <>
      <button type="button" className="texto" onClick={abrir}>Sobre</button>
      <dialog ref={janela} aria-labelledby="sobre-titulo">
        <h2 id="sobre-titulo">Akko Native {version}</h2>
        <div className="procurar">
          {podeProcurar ? (
            <button type="button" className="botao" aria-disabled={s.tipo === "procurando"} onClick={() => void procurar()}>Procurar atualização</button>
          ) : <BotaoAtualizar atualizacao={atualizacao} />}
          <span role="status">{s.tipo === "procurando" ? "Procurando" : s.tipo === "emDia" ? "Você já tem a versão mais nova." : s.tipo === "falhou" ? s.texto : null}</span>
        </div>
        <p>Ao abrir, o app pergunta ao GitHub se há versão nova. Só instala quando você pede, e baixa só os arquivos que mudaram.</p>
        {diagnostico && (
          <p className={diagnostico.servico ? undefined : "alerta"}>
            {diagnostico.servico
              ? "Se o receptor travar, a conexão dele é refeita sozinha, com o app aberto ou fechado."
              : "O serviço que destrava o receptor está parado. Reinicie o computador; se continuar assim, instale o app de novo."}
          </p>
        )}
        <div className="procurar">
          <button type="button" className="botao" onClick={() => void copiar()}>Copiar registros</button>
          <span role="status">{copia ?? "Ajudam a explicar uma queda. Não têm nada do que você digita."}</span>
        </div>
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
