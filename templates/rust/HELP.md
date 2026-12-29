# Как написать сценарий Workflow

Редактируй только `src/workflow.rs`. Если у тебя есть только поле исходного кода, верни полное содержимое этого файла без Markdown. Оставь точку входа `pub fn run() -> Result<(), String>`. Допустим эквивалент `pub fn run() -> Outcome`. Свои типы, функции и состояние объявляй в этом же файле.

Проект использует Rust 2021 и стандартную библиотеку (Rust 1.72+). Внешних зависимостей нет. Не меняй Cargo.toml, main.rs и библиотечные модули. Если задача требует недоступного клиента или зависимости, сообщи об этом. AgentBlock вызывает заданную тобой функцию. Он сам не подключается к Core, не создаёт агента, не отправляет сообщения модели и не проверяет JSON Schema.

## Запуск

Из каталога с Cargo.toml можно выполнить `cargo check` и `cargo run -- "один   два"`. Начальный сценарий берёт первый аргумент, убирает лишние пробелы и печатает `один два`. Без аргументов ожидается `Hello, workflow!`. Строка из одних пробелов приводит к ошибке `Empty input`.

## Минимальный сценарий с ветвлением

```rust
use crate::primitives::*;

pub fn run() -> Outcome
{
    let mut rt = Runtime::new(0_u32);
    let start = trigger::<_, i32>(&mut rt);
    let sign = if_block(&mut rt, |_, n: &i32| *n >= 0);
    let positive = sink(&mut rt, |count, n: i32| {
        *count += 1;
        println!("{n}");
    });
    let negative = sink(&mut rt, |_, n: i32| eprintln!("{n}"));

    link(&start.outputs, &sign.input)?;
    link(&sign.outputs.0, &positive.input)?;
    link(&sign.outputs.1, &negative.input)?;
    rt.dispatch(&start.input, 7)?;
    rt.run()
}
```

## Граф и состояние

Импортируй нужные элементы из `crate::primitives` и `crate::agent_block`. Можно использовать обычные функции, enum, match и циклы Rust.

- `Runtime::new(state)` создаёт очередь и хранит общее состояние в `rt.state`. Для сценария без состояния передай `()`. Каждый граф живёт в одном Runtime.
- `Block<C, I, P>` содержит `input: InputPort<C, I>` и `outputs: P`. C обозначает тип состояния, I — вход, P — один выход или набор портов. У каждого выхода максимум одна связь. К одному входу можно подключить несколько выходов.
- `link(&source, &target)?` требует одинаковые типы данных. Повторное подключение занятого выхода вернёт ошибку. Для смены связи вызови `unlink(&source)`. Неподключённый выход отбрасывает значение.
- `rt.dispatch(&block.input, value)?` ставит сообщение в очередь. `rt.run()?` обрабатывает её до завершения всех задач. При цикле предусмотри условие выхода. Ошибка обработчика завершает его ветку, остальные продолжаются. В конце run возвращает собранные ошибки. Паника Rust не преобразуется в ошибку блока.
- `Composition { inputs, outputs }` группирует существующие порты, например `Composition { inputs: start.input.clone(), outputs: sign.outputs.clone() }`. Клонирование порта сохраняет связь с исходным блоком.
- Обработчики вызываются многократно и используют Fn. Для изменяемых данных используй состояние. Захватывай локальные значения через move. Сообщения и замыкания должны быть 'static, например String вместо ссылки на локальную строку.

## Стандартные блоки

Первый аргумент всех конструкторов — `&mut rt`. У одиночного выхода обращайся к `block.outputs` напрямую.

| Конструктор | Действие |
| --- | --- |
| `trigger::<_, T>(&mut rt)`, `node::<_, T>(&mut rt)` | Передают T без изменений. Trigger запускается через dispatch. |
| `map(&mut rt, transform)` | Вызывает transform(&mut C, I) и передаёт O. |
| `sink(&mut rt, consume)` | Вызывает consume(&mut C, I) и завершает ветку. |
| `if_block(&mut rt, test)` | test(&mut C, &I) возвращает bool. Выход .0 для true, .1 для false. |
| `router(&mut rt, &["a", "b"], select)?` | select(&mut C, &I) возвращает String. Подключай `&block.outputs["a"]`. Неизвестный маршрут возвращает ошибку. |
| `broadcast::<_, T>(&mut rt, &["a", "b"])?` | Принимает std::rc::Rc<T> и передаёт ссылки на одно значение в порядке имён. Для входа используй Rc::new(value). |

Для собственного блока задай выходы и отправляй данные явно. Пример внутри run при любом типе состояния C.

```rust
let parse = rt.block(OutputPort::<_, u32>::default(), |ctx, text: String, out| {
    let n = text.parse::<u32>().map_err(|e| e.to_string())?;
    out.send(ctx, n)
});
```

## AgentBlock

`agent_block(&mut rt, "id", behavior)` вызывает behavior(&mut C, &I) один раз на вход. Верни `Ok(value)` или `Err(String)`. Единственный выход передаёт `AgentCompletion<I, O>` с полями `agent_id`, `input` и `result: Result<O, String>`. Вход сохраняется без копирования. Обработай обе ветки result. При необходимости сохрани ошибку в состоянии и верни её из run, как в стартовом файле.

Асинхронный вариант принимает функцию, возвращающую Future. Скопируй нужные данные перед async move. Ссылки на состояние и вход нельзя удерживать во время ожидания.

```rust
let worker = agent_block_async(&mut rt, "length", |_, input: &String| {
    let text = input.clone();
    async move { Ok(text.chars().count()) }
});
```

Для отложенной проверки используй `create_agent_executor` или `create_agent_executor_async` с теми же аргументами. На вход подай `AgentInvocation::new(value, move || ...)`. Например, внутри run при импорте обоих модулей:

```rust
let active = std::rc::Rc::new(std::cell::Cell::new(true));
let flag = active.clone();
let worker = create_agent_executor(&mut rt, "double", |_, n: &i32| Ok(*n * 2));
let request = AgentInvocation::new(5, move || flag.get());
rt.dispatch(&worker.input, request)?;
active.set(false);
```

При обработке очереди проверка вернёт false. Функция не запустится, а на выход придёт ошибка `Invocation expired before execution`. Подключи приёмник до запуска очереди. Тип результата в этом примере — `AgentCompletion<AgentInvocation<i32>, i32>`, исходное число доступно через `done.input.input`. Проверка не отменяет уже начатую работу.

Runtime опрашивает Future в одном потоке. Для собственного асинхронного блока доступен `ctx.defer(future, move |ctx, value| out.send(ctx, value))`, где out — заранее клонированный OutputPort. Не блокируй поток длительным ожиданием и не используй операции, требующие среды Tokio. Если Future не проснётся, run будет ждать.
