# Построение графа

Создай `Graph<Context>` и передай ему начальное состояние. Все блоки графа получают один и тот же объект через первый аргумент обработчика. В примере автор создаёт черновик, редактор исправляет пробелы, а последний блок сохраняет итоговый текст в `graph.context.result`.

## Полный пример с двумя локальными агентами

```ts
import { Block, Graph, link } from "../src/primitives/index.ts";
import type { Workflow } from "../src/types.ts";

interface Context
{
    result?: string;
}

// Локальные заглушки агентов. Модель и подключение к Core не нужны.
async function author(topic: string): Promise<string>
{
    return `   Сегодня   разбираем   тему «${topic}»   `;
}

async function editor(draft: string): Promise<string>
{
    return draft.trim().replace(/\s+/gu, " ") + ".";
}

// Один и тот же блок подходит для любой функции вида строка → Promise<string>.
class LocalAgent extends Block<Context, string, { output: string }>
{
    private readonly call: (input: string) => Promise<string>;

    constructor(call: (input: string) => Promise<string>)
    {
        super(["output"]);
        this.call = call;
    }

    public async handle(_ctx: Context, input: string)
    {
        return { output: await this.call(input) };
    }
}

export default {
    async run(workflow)
    {
        const graph = new Graph<Context>({}, workflow.signal);

        const writer = new LocalAgent(author);
        const reviewer = new LocalAgent(editor);
        const finish = graph.sink<string>((ctx, text) =>
        {
            ctx.result = text;
        });

        link(writer.outputs.output, reviewer.input);
        link(reviewer.outputs.output, finish.input);

        // Первый агент сам служит точкой входа в граф.
        const topic = workflow.args[0] ?? "Как работает граф";
        await graph.run(writer.input, topic);

        return graph.context.result;
    }
} satisfies Workflow;
```

## Блоки и связи

У каждого блока один вход `input` и набор выходов `outputs`. В примере входом графа служит `writer.input`. Выход `writer.outputs.output` передаёт строку на вход редактора. Типы данных на концах связи должны быть совместимы.

| Фабрика | Что делает блок |
| --- | --- |
| `graph.trigger<I>()` | Передаёт вход на `output`. Удобен как отдельная точка входа. |
| `graph.node<I>()` | Передаёт значение без изменений на `output`. |
| `graph.map<I, O>(transform)` | Синхронно преобразует вход типа I в значение типа O на `output`. |
| `graph.if<I>(test)` | По результату синхронного предиката выбирает `outputs.true` или `outputs.false`. |
| `graph.router<I, P>(names, select)` | Синхронно выбирает один выход по имени. |
| `graph.broadcast<I, P>(names)` | Передаёт одно значение во все ветки без копирования. |
| `graph.sink<I>(consume)` | Завершает ветку и дожидается результата асинхронного обработчика. |

Для именованных выходов P задай объединение имён. Например, у `graph.broadcast<string, "log" | "save">(["log", "save"])` есть выходы `outputs.log` и `outputs.save`.

- Соединяй порты через `link(выход, вход)`. У каждого выхода одна связь. Для смены связи вызови `unlink(выход)`. Неподключённые выходы пропускаются.
- Для асинхронного преобразования создай подкласс `Block`, как `LocalAgent` в примере. Передай имена выходов в `super` и верни из `handle` объект со значениями для активных выходов.
- Для объединения блоков в переиспользуемую часть графа передай существующие порты в `new Composition(inputs, outputs)`.
- В цикле предусмотри условие выхода. Перед чтением состояния дождись `await graph.run(вход, значение)`. Этот вызов ждёт все свои ветки. Параллельные вызовы на одном графе разделяют контекст.
