# Сценарий Workflow на TypeScript

Редактируй только `src/workflow.ts`. Если требуется вернуть исходник, верни полное содержимое этого файла без Markdown. Сохрани именованный экспорт `run(args: string[]): Promise<void>`. Объявляй свои типы, функции и блоки в том же файле. Для вывода используй console.log, для ошибки выбрасывай Error. Точка входа передаёт аргументы командной строки и устанавливает код выхода 1 при исключении.

## Проверка и запуск

Нужен Node.js 24 или новее. Из каталога с package.json выполни один раз `npm ci` для установки инструментов проверки. После изменения сценария достаточно `npm run check`. Команда проверяет типы без генерации JavaScript. Для запуска используй `npm start -- "один   два"` или `node src/main.ts "один   два"`. Начальный пример печатает `один два`. Без аргументов он печатает `Hello, workflow!`.

Node.js исполняет исходники напрямую. Указывай расширение .ts в относительных импортах, для типов используй import type. Избегай enum, параметров конструктора с модификаторами доступа и другого синтаксиса, требующего преобразования. Внешних зависимостей времени выполнения нет.

## Минимальный сценарий

```ts
import { link, Runtime, SinkBlock, Trigger } from "./primitives.ts";
import type { WorkflowContext } from "./primitives.ts";

interface Context extends WorkflowContext<Context>
{
    count: number;
}

export async function run(args: string[]): Promise<void>
{
    const runtime = new Runtime<Context>();
    const ctx: Context = { runtime, count: 0 };
    const start = new Trigger<Context, string>();
    const finish = new SinkBlock<Context, string>((ctx, message) =>
    {
        ctx.count++;
        console.log(message);
    });

    link(start.outputs.output, finish.input);
    runtime.dispatch(start.input, ctx, args[0] ?? "Hello");
    await runtime.whenIdle();
    console.log(ctx.count);
}
```

## Граф

Все примитивы экспортируются из `./primitives.ts`. C означает контекст, I — вход, O — результат, P — объединение строковых имён портов.

- `link(source.outputs.output, target.input)` соединяет совместимые порты. У выхода одна связь. Для переподключения вызови `unlink(source.outputs.output)`. Неподключённый выход отбрасывает значение.
- `runtime.dispatch(port, ctx, input)` ставит активацию в очередь через setImmediate. Циклы допустимы, задай условие выхода.
- После dispatch вызови `await runtime.whenIdle()`. Он ждёт завершения всех запланированных блоков и их потомков. Ошибки обработчиков возвращаются после завершения остальных веток. Несколько ошибок объединяются в AggregateError.
- Все ветки получают один контекст. Пока одна ветка ждёт await, другая может изменить состояние. Для конкурирующих задач сохраняй идентификатор запроса и проверяй актуальность результата.
- Не запускай фоновые Promise без ожидания. Внутри обработчика нельзя ждать whenIdle своего графа, так как он ждёт и этот обработчик.

| Блок | Поведение |
| --- | --- |
| Trigger<C, I>, NodeBlock<C, I> | Передают вход на output. |
| IfBlock<C, I> | Предикат (ctx, input) выбирает выход true или false. |
| MapBlock<C, I, O> | Синхронная функция (ctx, input) возвращает значение для output. |
| Router<C, I, P> | Принимает массив имён и функцию выбора одного имени. |
| Broadcast<C, I, P> | Передаёт один объект без копирования на все перечисленные выходы. |
| SinkBlock<C, I> | Синхронный обработчик завершает ветку. Его Promise не отслеживается. |
| Composition | Группирует существующие входы и выходы без дополнительного шага выполнения. |

Для асинхронной обработки создай подкласс Block либо используй AgentBlock. В собственном блоке перечисли выходы в super и верни из handle объект с нужными выходами. Например, в файле с Context добавь импорт Block из ./primitives.ts и объяви класс:

```ts
class Length extends Block<Context, string, { size: number }>
{
    constructor()
    {
        super(["size"]);
    }

    public async handle(_ctx: Context, input: string): Promise<{ size: number }>
    {
        return { size: input.length };
    }
}
```

## AgentBlock

Импортируй AgentBlock и createAgentExecutor из `./agent-block.ts`, а AgentCompletion и AgentInvocation через import type. Пример с полным подключением есть в стартовом workflow.ts.

`new AgentBlock<C, I, O>(agentId, behavior)` вызывает behavior(ctx, input) один раз на активацию. Функция возвращает O или Promise<O>. Выход completed передаёт AgentCompletion<I, O> с полями type, agentId, input и ok. При ok === true читай value, иначе error. Ошибка behavior передаётся в completed. Чтобы провалить сценарий, выброси Error в обработчике результата.

`createAgentExecutor<C, I, O>(agentId, behavior)` принимает на вход AgentInvocation<I> вида `{ input, canStart: () => boolean }`. При false перед началом работы возвращает ошибку `Invocation expired before execution`. Запущенную операцию эта проверка не отменяет. Исходное значение доступно в done.input.input.

AgentBlock сам не создаёт агента Core, не добавляет сообщения в сессию и не передаёт модели схему. Результат берётся из behavior. Клиент Core в этот шаблон пока не входит.
