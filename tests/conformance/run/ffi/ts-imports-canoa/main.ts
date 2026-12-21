// A TypeScript entry file on Node: its top-level code calls the Canoa module `todos.cn` through its output name.
import { addTodo, finish, openCount, titles } from "./todos.cn.ts";

const list = [addTodo("milk"), finish(addTodo("eggs")), addTodo("tea")];
console.log(titles(list));
console.log(openCount(list));
console.log(JSON.stringify(list[1]));
