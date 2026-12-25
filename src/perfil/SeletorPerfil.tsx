import { Grupo, type Item } from "../Grupo";

export const PERFIS = [1, 2, 3, 4];
const ITENS = PERFIS.map((n): Item<number> => ({ id: n, valor: n, nome: String(n), dica: `Alt+${n}` }));
const nada = () => {};

/** O número só muda quando o teclado confirma. Seta move o foco; Enter, Espaço ou clique trocam. */
export function SeletorPerfil({ ativo, desativado, trocar }: { ativo: number | null; desativado: boolean; trocar(n: number): void }) {
  return (
    <div className="perfil">
      <span>Perfil</span>
      <Grupo rotulo="Perfil" classe="opcoes" itens={ITENS} marcado={ativo} desativado={desativado} aoEscolher={trocar} aoAndar={nada} />
    </div>
  );
}
