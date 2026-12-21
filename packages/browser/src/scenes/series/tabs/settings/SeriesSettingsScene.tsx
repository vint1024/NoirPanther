import { useGraphQLMutation, useSDK, useSuspenseGraphQL } from '@stump/client'
import { Button, ConfirmationModal } from '@stump/components'
import { graphql, MetadataResetImpact, SeriesKind, UserPermission } from '@stump/graphql'
import { useQueryClient } from '@tanstack/react-query'
import { Suspense, useCallback, useEffect, useState } from 'react'
import { useNavigate } from 'react-router'
import { toast } from 'sonner'

import { SceneContainer } from '@/components/container'
import { ResetMetadata } from '@/components/metadata/metadataEditor'
import { useSeriesContext } from '@/components/series/context'
import { SeriesMetadataEditor } from '@/components/series/metadata'
import SeriesTagEditor from '@/components/series/SeriesTagEditor'
import { SettingsSection } from '@/components/sharedLayout'
import { useAppContext } from '@/context'
import { useTranslate } from '@/hooks/useTranslate'
import { usePaths } from '@/paths'
import { invalidateThumbnailQueries } from '@/utils/query'

import MergeSeriesSection from './MergeSeriesSection'

const query = graphql(`
	query SeriesSettingsScene($id: ID!) {
		seriesById(id: $id) {
			id
			library {
				id
			}
			tags {
				id
				name
			}
			metadata {
				...SeriesMetadataEditor
			}
		}
	}
`)

const resetMetadataMutation = graphql(`
	mutation SeriesSettingsSceneResetMetadata($id: ID!, $impact: MetadataResetImpact!) {
		resetSeriesMetadata(id: $id, impact: $impact) {
			id
		}
	}
`)

// NoirPanther (B10): deleting a series from its settings
const deleteSeriesMutation = graphql(`
	mutation SeriesSettingsSceneDeleteSeries($id: ID!) {
		deleteSeries(id: $id)
	}
`)

export default function SeriesSettingsScene() {
	const { t } = useTranslate()
	const { sdk } = useSDK()
	const { series } = useSeriesContext()
	const { checkPermission } = useAppContext()
	const paths = usePaths()
	const navigate = useNavigate()

	const {
		data: { seriesById },
	} = useSuspenseGraphQL(query, sdk.cacheKey('seriesById', [series.id, 'settings']), {
		id: series.id ?? '',
	})

	const queryClient = useQueryClient()
	const { mutate: resetMetadata } = useGraphQLMutation(resetMetadataMutation, {
		onSuccess: () => invalidateThumbnailQueries(queryClient),
	})

	const client = useQueryClient()
	const [showDeleteConfirm, setShowDeleteConfirm] = useState(false)
	const { mutate: deleteSeries, isPending: isDeleting } = useGraphQLMutation(deleteSeriesMutation, {
		onSuccess: () => {
			toast.success(t('seriesSettingsScene.delete.toasts.deleted'))
			setShowDeleteConfirm(false)
			client.invalidateQueries({ queryKey: [sdk.cacheKeys.series] })
			client.invalidateQueries({ queryKey: [sdk.cacheKeys.libraries] })
			const libraryId = seriesById?.library?.id
			navigate(libraryId ? paths.librarySeries(libraryId) : paths.libraries())
		},
		onError: (error) => {
			console.error('Failed to delete series', error)
			toast.error(t('seriesSettingsScene.delete.toasts.failed'))
		},
	})

	const handleResetMetadata = useCallback(
		(impact: MetadataResetImpact) =>
			resetMetadata(
				{ id: series.id, impact },
				{
					onSuccess: () => {
						// resetting the books of a virtual series takes them all out of it, which deletes it
						if (series.kind === SeriesKind.Virtual && impact !== MetadataResetImpact.Series) {
							navigate(paths.librarySeries(series.library.id))
						}
					},
				},
			),
		[resetMetadata, series.id, series.kind, series.library.id, navigate, paths],
	)

	useEffect(() => {
		if (!seriesById) {
			navigate(paths.notFound())
		}
	}, [seriesById, navigate, paths])

	if (!seriesById) {
		return null
	}

	return (
		<SceneContainer variant="settings" className="max-w-[unset]">
			{checkPermission(UserPermission.EditMetadata) && (
				<Suspense>
					<SeriesTagEditor seriesId={seriesById.id} tags={seriesById.tags} />
				</Suspense>
			)}

			<SettingsSection
				title={t('seriesSettingsScene.metadata.heading')}
				description={t('seriesSettingsScene.metadata.description')}
				actions={
					checkPermission(UserPermission.EditMetadata) && (
						<ResetMetadata
							isVirtual={series.kind === SeriesKind.Virtual}
							onConfirmReset={handleResetMetadata}
						/>
					)
				}
			>
				<SeriesMetadataEditor seriesId={seriesById.id} data={seriesById.metadata} />
			</SettingsSection>

			{checkPermission(UserPermission.ManageLibrary) && (
				<Suspense>
					<MergeSeriesSection
						seriesId={seriesById.id}
						isVirtual={series.kind === SeriesKind.Virtual}
					/>
				</Suspense>
			)}

			{checkPermission(UserPermission.ManageLibrary) && (
				<SettingsSection
					title={t('seriesSettingsScene.delete.heading')}
					description={t('seriesSettingsScene.delete.description')}
				>
					<div className="flex">
						<Button
							type="button"
							variant="destructive"
							disabled={isDeleting}
							onClick={() => setShowDeleteConfirm(true)}
						>
							{t('seriesSettingsScene.delete.button')}
						</Button>
					</div>
					<ConfirmationModal
						title={t('seriesSettingsScene.delete.confirm.title')}
						description={t('seriesSettingsScene.delete.confirm.description')}
						confirmText={t('seriesSettingsScene.delete.confirm.confirm')}
						confirmVariant="destructive"
						confirmIsLoading={isDeleting}
						isOpen={showDeleteConfirm}
						onClose={() => setShowDeleteConfirm(false)}
						onConfirm={() => deleteSeries({ id: series.id })}
						trigger={null}
					/>
				</SettingsSection>
			)}
		</SceneContainer>
	)
}
