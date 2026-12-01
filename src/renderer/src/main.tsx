import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'

import { App } from './app'
import { CrashGuard } from './components/crash-guard'
import './styles/global.css'
import './styles/app.css'
import './styles/entrance.css'
import './styles/stage.css'
import './styles/rail.css'
import './styles/controls.css'
import './styles/overlay.css'

const container = document.getElementById('root')
if (!container) throw new Error('#root missing from index.html')

// One attribute on the root element, so CSS can reserve what a Mac's traffic
// lights need over the title bar without every component asking the bridge
// which system it is on.
document.documentElement.dataset.platform = window.mirante.platform

createRoot(container).render(
  <StrictMode>
    <CrashGuard>
      <App />
    </CrashGuard>
  </StrictMode>
)
