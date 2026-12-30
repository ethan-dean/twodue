import React from 'react';
import type { InlineEdit } from '../hooks/useInlineEdit';

const InlineEditInput: React.FC<{ edit: InlineEdit; className: string }> = ({
  edit,
  className,
}) => (
  <input
    type="text"
    className={className}
    value={edit.draft}
    onChange={event => edit.change(event.target.value)}
    onFocus={event => event.target.select()}
    onBlur={() => void edit.finish()}
    onKeyDown={edit.onKeyDown}
    onClick={event => event.stopPropagation()}
    disabled={edit.isSaving}
    autoFocus
  />
);

export default InlineEditInput;
