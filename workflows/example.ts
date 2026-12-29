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
