import React from 'react';

const Loading: React.FC<{ text?: string }> = ({ text = 'Loading...' }) => (
  <div className="loading-container">
    <div className="loading-spinner">{text}</div>
  </div>
);

export default Loading;
