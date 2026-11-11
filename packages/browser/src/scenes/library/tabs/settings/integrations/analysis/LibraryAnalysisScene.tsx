import { Alert, AlertDescription, AlertTitle } from '@stump/components'
import { AlertTriangle } from 'lucide-react'

import { useTranslate } from '@/hooks/useTranslate'

import AnalyzeMedia from './AnalyzeMedia'

export default function LibraryAnalysisScene() {
	const { t } = useTranslate()
	return (
		<div className="gap-12 flex flex-col">
			<Alert variant="warning">
				<AlertTriangle />
				<AlertTitle>
					{t(
						'scenes.library.tabs.settings.integrations.analysis.LibraryAnalysisScene.workInProgress',
					)}
				</AlertTitle>
				<AlertDescription>
					{t(
						'scenes.library.tabs.settings.integrations.analysis.LibraryAnalysisScene.workInProgressDescription',
					)}
				</AlertDescription>
			</Alert>

			<AnalyzeMedia />
		</div>
	)
}
