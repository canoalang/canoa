import { open, type Todo } from "./todo.cn.ts";

const todos: Todo[] = [
  { id: 1, title: "Build the host", done: true },
  { id: 2, title: "Open the page", done: false },
];

for (const { title } of open(todos)) {
  const item = document.createElement("li");
  item.textContent = title;
  document.querySelector("#open")?.append(item);
}
