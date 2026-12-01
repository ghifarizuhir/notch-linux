import { useCallback, useEffect, useState } from "react";
import {
  addTodo,
  clearCompletedTodos,
  deleteTodo,
  listTodos,
  onTodosChanged,
  setTodoDone,
} from "../api";
import type { Todo } from "../types";

export interface TodosState {
  todos: Todo[];
  loading: boolean;
  error: string | null;
  add: (title: string) => Promise<void>;
  toggle: (id: number, done: boolean) => Promise<void>;
  remove: (id: number) => Promise<void>;
  clearDone: () => Promise<void>;
}

export function useTodos(): TodosState {
  const [todos, setTodos] = useState<Todo[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setTodos(await listTodos());
      setError(null);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    onTodosChanged(() => void load()).then((off) => {
      if (cancelled) off();
      else unlisten = off;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [load]);

  const add = useCallback(async (title: string) => {
    const trimmed = title.trim();
    if (!trimmed) return;
    const tempId = -Date.now();
    const optimistic: Todo = {
      id: tempId,
      title: trimmed,
      done: false,
      createdAt: Date.now(),
      completedAt: null,
    };
    setTodos((current) => [optimistic, ...current]);
    try {
      const created = await addTodo(trimmed);
      setTodos((current) =>
        current.map((todo) => (todo.id === tempId ? created : todo)),
      );
      setError(null);
    } catch (cause) {
      setTodos((current) => current.filter((todo) => todo.id !== tempId));
      setError(String(cause));
      throw cause;
    }
  }, []);

  const toggle = useCallback(
    async (id: number, done: boolean) => {
      const previous = todos.find((todo) => todo.id === id);
      setTodos((current) =>
        current.map((todo) =>
          todo.id === id
            ? {
                ...todo,
                done,
                completedAt: done ? Date.now() : null,
              }
            : todo,
        ),
      );
      try {
        await setTodoDone(id, done);
        setError(null);
      } catch (cause) {
        if (previous) {
          setTodos((current) =>
            current.map((todo) => (todo.id === id ? previous : todo)),
          );
        }
        setError(String(cause));
      }
    },
    [todos],
  );

  const remove = useCallback(
    async (id: number) => {
      const removed = todos.find((todo) => todo.id === id);
      setTodos((current) => current.filter((todo) => todo.id !== id));
      try {
        await deleteTodo(id);
        setError(null);
      } catch (cause) {
        if (removed) setTodos((current) => [removed, ...current]);
        setError(String(cause));
      }
    },
    [todos],
  );

  const clearDone = useCallback(async () => {
    const previous = todos;
    setTodos((current) => current.filter((todo) => !todo.done));
    try {
      await clearCompletedTodos();
      setError(null);
    } catch (cause) {
      setTodos(previous);
      setError(String(cause));
    }
  }, [todos]);

  return { todos, loading, error, add, toggle, remove, clearDone };
}
