import { useRef } from "react";
import { version } from "../package.json";
import licencaPoppins from "./fontes/OFL.txt?raw";

export function Sobre() {
  const janela = useRef<HTMLDialogElement>(null);
  return (
    <>
      <button type="button" className="texto" onClick={() => janela.current?.showModal()}>Sobre</button>
      <dialog ref={janela} aria-labelledby="sobre-titulo">
        <h2 id="sobre-titulo">Akko Native {version}</h2>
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
