import React, { type ReactNode } from 'react';
import { X } from 'lucide-react';
import { classesPure } from '../utils/classes';

interface ModalProps {
  title: string;
  className?: string;
  onClose: () => void;
  children: ReactNode;
}

const Modal: React.FC<ModalProps> = ({ title, className, onClose, children }) => (
  <div className="modal-overlay" onClick={onClose}>
    <div
      className={classesPure('modal-content', className)}
      onClick={event => event.stopPropagation()}
    >
      <div className="modal-header">
        <h2>{title}</h2>
        <button type="button" className="btn-close" onClick={onClose}>
          <X size={20} />
        </button>
      </div>
      {children}
    </div>
  </div>
);

export default Modal;
