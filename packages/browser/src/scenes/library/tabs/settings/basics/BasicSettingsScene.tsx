import { zodResolver } from '@hookform/resolvers/zod'
import { useSDK, useSuspenseGraphQL } from '@stump/client'
import { Button, Form } from '@stump/components'
import { graphql, UserPermission } from '@stump/graphql'
import { useCallback, useMemo, useState } from 'react'
import { useForm, useWatch } from 'react-hook-form'

import DirectoryPickerModal from '@/components/DirectoryPickerModal'
import {
	buildSchema,
	CreateOrUpdateLibrarySchema,
	formDefaults,
	intoThumbnailConfig,
	normalizePath,
} from '@/components/library/createOrUpdate'
import { BasicLibraryInformation } from '@/components/library/createOrUpdate/sections'
import { useAppContext } from '@/context'
import { useTranslate } from '@/hooks/useTranslate'

import { useLibraryManagement } from '../context'

const query = graphql(`
	query BasicSettingsSceneExistingLibraries {
		libraries(pagination: { none: { unpaginated: true } }) {
			nodes {
				id
				name
				path
			}
		}
	}
`)

export default function BasicSettingsScene() {
	const { t } = useTranslate()
	const { library, patch } = useLibraryManagement()
	const { sdk } = useSDK()
	const {
		data: {
			libraries: { nodes: libraries },
		},
	} = useSuspenseGraphQL(query, [sdk.cacheKeys.libraryCreateLibraryQuery])
	const { checkPermission } = useAppContext()

	const schema = useMemo(() => buildSchema(libraries, library), [libraries, library])
	const form = useForm<CreateOrUpdateLibrarySchema>({
		defaultValues: formDefaults(library),
		reValidateMode: 'onChange',
		resolver: zodResolver(schema),
	})

	const [pickerTarget, setPickerTarget] = useState<'path' | `extraPaths.${number}` | null>(null)
	const [path, name, description, tags, extraPaths, libraryType, oneshotsDirectory] = useWatch({
		control: form.control,
		name: ['path', 'name', 'description', 'tags', 'extraPaths', 'libraryType', 'oneshotsDirectory'],
	})

	const hasChanges = useMemo(() => {
		const currentTagSet = new Set(tags?.map(({ label }) => label) || [])
		const libraryTagSet = new Set(library?.tags?.map(({ name }) => name) || [])
		const currentExtraPaths = (extraPaths ?? []).filter(Boolean).map(normalizePath)
		const libraryExtraPaths = library?.extraPaths ?? []
		const differentLibraryType = library?.config?.libraryType !== libraryType
		const existingOneshotsDirectory = library?.config?.oneshotsDirectory || null

		return (
			library?.path !== normalizePath(path) ||
			library?.name !== name ||
			library?.description !== description ||
			currentExtraPaths.length !== libraryExtraPaths.length ||
			currentExtraPaths.some((p) => !libraryExtraPaths.includes(p)) ||
			[...currentTagSet].some((tag) => !libraryTagSet.has(tag)) ||
			[...libraryTagSet].some((tag) => !currentTagSet.has(tag)) ||
			differentLibraryType ||
			existingOneshotsDirectory !== oneshotsDirectory
		)
	}, [library, path, name, description, tags, extraPaths, libraryType, oneshotsDirectory])

	const handleSubmit = useCallback(
		(values: CreateOrUpdateLibrarySchema) => {
			const newExtraPaths = values.extraPaths.filter(Boolean)
			const oldExtraPaths = library.extraPaths ?? []
			const extraPathsChanged =
				newExtraPaths.length !== oldExtraPaths.length ||
				newExtraPaths.some((p) => !oldExtraPaths.includes(p))

			patch({
				config: {
					thumbnailConfig: intoThumbnailConfig(values.thumbnailConfig),
					libraryType: values.libraryType,
					oneshotsDirectory: values.oneshotsDirectory,
				},
				description: values.description,
				extraPaths: newExtraPaths,
				name: values.name,
				path: values.path,
				scanAfterPersist: library.path !== values.path || extraPathsChanged,
				tags: values.tags?.map(({ label }) => label),
			})
		},
		[patch, library],
	)

	return (
		<Form form={form} onSubmit={handleSubmit} fieldsetClassName="flex flex-col gap-12">
			{checkPermission(UserPermission.FileExplorer) && (
				<DirectoryPickerModal
					isOpen={!!pickerTarget}
					onClose={() => setPickerTarget(null)}
					startingPath={path}
					onPathChange={(newPath) => {
						if (newPath && pickerTarget) {
							form.setValue(pickerTarget, newPath, { shouldDirty: true })
						}
						setPickerTarget(null)
					}}
				/>
			)}

			<BasicLibraryInformation onPickDirectory={setPickerTarget} />

			<div>
				<Button type="submit" disabled={!hasChanges}>
					{t('librarySettingsScene.basics.form.submit')}
				</Button>
			</div>
		</Form>
	)
}
