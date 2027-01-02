import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import './index.css';

interface ErrorBoundaryState {
  error: Error | null;
}

class AppErrorBoundary extends React.Component<
  { children: React.ReactNode },
  ErrorBoundaryState
> {
  state: ErrorBoundaryState = { error: null };

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return { error };
  }

  componentDidCatch(error: Error) {
    console.error('OpenStation UI error:', error);
  }

  render() {
    if (this.state.error) {
      return (
        <div className="flex h-screen w-screen flex-col items-center justify-center gap-4 bg-[#1B1E23] p-6 text-center text-[#EAECEF]">
          <div className="max-w-md rounded-2xl border border-white/10 bg-[#14171C] p-6 shadow-2xl">
            <h1 className="text-base font-semibold text-white">Something went wrong</h1>
            <p className="mt-2 break-words font-mono text-xs text-rose-300">
              {this.state.error.message || String(this.state.error)}
            </p>
            <button
              onClick={() => window.location.reload()}
              className="mt-4 rounded-lg bg-[#1E90FF] px-4 py-2 text-xs font-semibold text-white hover:bg-[#298CFF]"
            >
              Reload UI
            </button>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <AppErrorBoundary>
      <App />
    </AppErrorBoundary>
  </React.StrictMode>
);
