# Este fork

Fork pessoal do [Handy](https://github.com/cjpais/Handy) com recursos extras.
Tudo o que é do fork mora em pastas próprias, para que puxar as atualizações
oficiais continue sendo um merge simples.

## Onde fica cada coisa

| Recurso | Arquivos do fork |
| --- | --- |
| Aba **Painel** (dashboard) | `src/fork/dashboard/`, `src/fork/i18n.ts`, `src-tauri/src/fork/` |

Linhas acrescentadas em arquivos do upstream (todas marcadas com `Fork`):

- `src-tauri/src/lib.rs`: `mod fork;`, `fork::dashboard::init(...)` e o comando
  `fork::dashboard::get_dashboard_events` na lista de comandos.
- `src/components/Sidebar.tsx`: dois imports e a entrada `dashboard`.
- `src/bindings.ts`: gerado automaticamente pelo `tauri dev`; inclui
  `getDashboardEvents` e o tipo `DashboardEvent`.

As traduções do fork ficam em `src/fork/i18n.ts` (inglês e português), fora
de `src/i18n/locales`, para não gerar conflito nos arquivos de tradução.

## Como o Painel conta

O histórico do Handy guarda só os últimos ditados (5 por padrão). Por isso o
Painel mantém um registro próprio em `dashboard.db`, ao lado do `history.db`,
alimentado pelos eventos do histórico: uma linha por transcrição com palavras,
caracteres, duração do áudio (lida do WAV), idioma e o começo do texto. Apagar
um item no Histórico apaga o texto do registro, mas mantém os números.

"Tempo economizado" compara com digitar a 40 palavras por minuto, menos o tempo
falando.

## Puxar atualizações do Handy oficial

```bash
git remote add upstream https://github.com/cjpais/Handy.git   # uma vez
git fetch upstream
git checkout main
git merge upstream/main
# Se houver conflito, quase sempre é em uma das linhas "Fork" acima.
# Em src/bindings.ts, aceite a versão do upstream e rode `bun run tauri dev`
# para regenerar o arquivo.
git push origin main
```

O GitHub também oferece o botão **Sync fork** na página do seu fork.
