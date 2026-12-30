import React from 'react';
import { useTodos } from '../context/TodoContext';
import type { Todo } from '../types';
import { classesPure } from '../utils/classes';
import { sortedPure } from '../utils/ordering';
import { isSameTodoPure } from '../utils/todoState';
import InlineAdd from './InlineAdd';
import TodoSection from './TodoSection';

interface TodoListProps {
  todos: Todo[];
  date: Date;
  activeKey: string | null;
}

const TodoList: React.FC<TodoListProps> = ({ todos, date, activeKey }) => {
  const { createTodo, todoInMoveMode } = useTodos();
  const sorted = sortedPure(todos);
  const unfinished = sorted.filter(todo => !todo.isCompleted);
  const finished = sorted.filter(todo => todo.isCompleted);
  const isReordering = todos.some(todo => isSameTodoPure(todo, todoInMoveMode));

  return (
    <div className="todo-list-container">
      <div className={classesPure('todo-list', isReordering && 'reorder-mode')}>
        <TodoSection todos={unfinished} indexFirst={0} activeKey={activeKey} />
        <TodoSection todos={finished} indexFirst={unfinished.length} activeKey={activeKey} />
        {!isReordering && (
          <InlineAdd placeholder="Add a todo..." onAdd={text => createTodo(text, date)} />
        )}
      </div>
    </div>
  );
};

export default TodoList;
