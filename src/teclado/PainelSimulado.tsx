import { COPIAS } from "../copias/simulado";
import { CENARIOS, DESFECHOS, cenario, copias, desfecho } from "./simulado";

function Seletor({ nome, chave, valor, opcoes }: { nome: string; chave: string; valor: string; opcoes: string[] }) {
  const trocar = (novo: string) => {
    const p = new URLSearchParams(location.search);
    p.set(chave, novo);
    location.search = p.toString();
  };
  return (
    <label>
      {nome}{" "}
      <select value={valor} onChange={(e) => trocar(e.target.value)}>
        {opcoes.map((n) => <option key={n}>{n}</option>)}
      </select>
    </label>
  );
}

/** Só aparece no navegador comum, em desenvolvimento. `?limpo` esconde, para capturas. */
export default function PainelSimulado() {
  if (new URLSearchParams(location.search).has("limpo")) return null;
  return (
    <div className="simulado">
      <Seletor nome="Dados simulados" chave="cenario" valor={cenario} opcoes={Object.keys(CENARIOS)} />
      <Seletor nome="Gravações" chave="desfecho" valor={desfecho} opcoes={Object.keys(DESFECHOS)} />
      <Seletor nome="Cópias" chave="copias" valor={copias} opcoes={COPIAS} />
    </div>
  );
}
